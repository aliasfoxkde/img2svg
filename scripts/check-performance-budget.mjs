import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { readFile, writeFile } from "node:fs/promises";

const baselinePath = "docs/benchmarks/performance-baseline-v0.6.0.csv";
const budgetPath = "docs/benchmarks/performance-budget-v0.6.0.json";
const canaryBudgetPath = "docs/benchmarks/aak-performance-budget-canary.json";
const executable = "target/release/examples/quality_bench";

function parseCsv(text) {
  const [headerLine, ...lines] = text.trim().split(/\r?\n/);
  const headers = headerLine.split(",");
  return new Map(lines.map((line) => {
    const values = line.split(",");
    assert.equal(values.length, headers.length, `malformed benchmark row: ${line}`);
    return [values[0], Object.fromEntries(headers.map((header, index) => [header, values[index]]))];
  }));
}

async function runBenchmark() {
  const child = spawn(executable, ["crates/web/samples", "histogram"], { stdio: ["ignore", "pipe", "pipe"] });
  let stdout = "";
  let stderr = "";
  child.stdout.setEncoding("utf8");
  child.stderr.setEncoding("utf8");
  child.stdout.on("data", (chunk) => { stdout += chunk; });
  child.stderr.on("data", (chunk) => { stderr += chunk; });
  let peakRssKiB = 0;
  const sampleMemory = async () => {
    try {
      const status = await readFile(`/proc/${child.pid}/status`, "utf8");
      const match = status.match(/^VmHWM:\s+(\d+)\s+kB$/m);
      if (match) peakRssKiB = Math.max(peakRssKiB, Number(match[1]));
    } catch {}
  };
  const timer = setInterval(() => { void sampleMemory(); }, 20);
  const exitCode = await new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("close", (code) => resolve(code));
  });
  clearInterval(timer);
  await sampleMemory();
  assert.equal(exitCode, 0, `benchmark failed: ${stderr}`);
  assert.ok(peakRssKiB > 0, "could not sample child peak RSS from /proc");
  return { csv: stdout, peakRssKiB };
}

const recordBaseline = process.argv.includes("--record-baseline");
const selectedBudgetPath = existsSync(canaryBudgetPath) ? canaryBudgetPath : budgetPath;
const budget = recordBaseline ? null : JSON.parse(await readFile(selectedBudgetPath, "utf8"));
const result = await runBenchmark();
if (recordBaseline) {
  const current = parseCsv(result.csv);
  assert.equal(current.size, 26, "performance baseline must cover all 26 samples");
  await writeFile(baselinePath, result.csv);
  console.log(JSON.stringify({
    recorded: baselinePath,
    samples: current.size,
    peakRssKiB: result.peakRssKiB,
    platform: `${process.platform}/${process.arch}`,
    node: process.version,
  }, null, 2));
  process.exit(0);
}

const baseline = parseCsv(await readFile(baselinePath, "utf8"));
assert.equal(baseline.size, 26, "performance baseline must cover all 26 samples");
const current = parseCsv(result.csv);
assert.equal(current.size, baseline.size, "current run and baseline sample counts differ");
assert.ok(result.peakRssKiB <= budget.maxPeakRssKiB,
  `peak RSS ${result.peakRssKiB} KiB exceeds ${budget.maxPeakRssKiB} KiB`);

for (const [sample, expected] of baseline) {
  const actual = current.get(sample);
  assert.ok(actual, `current run omitted ${sample}`);
  for (const field of ["decode_ms", "trace_ms", "raster_ms"]) {
    const measured = Number(actual[field]);
    const reference = Number(expected[field]);
    const max = reference * budget.regressionFactor + budget.regressionFloorMs;
    assert.ok(Number.isFinite(measured), `${sample} has invalid ${field}`);
    assert.ok(measured <= max,
      `${sample} ${field} ${measured.toFixed(2)} ms exceeds budget ${max.toFixed(2)} ms`);
  }
}

console.log(JSON.stringify({
  samples: current.size,
  peakRssKiB: result.peakRssKiB,
  maxPeakRssKiB: budget.maxPeakRssKiB,
  regressionFactor: budget.regressionFactor,
  regressionFloorMs: budget.regressionFloorMs,
  platform: `${process.platform}/${process.arch}`,
  node: process.version,
}, null, 2));
