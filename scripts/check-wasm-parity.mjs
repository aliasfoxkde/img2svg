#!/usr/bin/env node
// Compare the Sharp and wasm-vips engines through a running local app:
//   node scripts/check-wasm-parity.mjs [--base http://localhost:3000] [--resolution 300] [--colors 6] [files...]
// Exits non-zero when an engine errors or the engines disagree on output size.
import fs from 'node:fs/promises';
import path from 'node:path';
import { SUPPORTED, formatTable, parseArgs, summarize } from './parity-lib.mjs';

const { options, files } = parseArgs(process.argv.slice(2));

async function* walk(directory) {
  for (const entry of await fs.readdir(directory, { withFileTypes: true })) {
    const full = path.join(directory, entry.name);
    if (entry.isDirectory()) yield* walk(full);
    else if (SUPPORTED.has(path.extname(entry.name).toLowerCase())) yield full;
  }
}

if (!files.length) {
  for await (const file of walk('samples')) files.push(file);
}
files.sort();

let failures = 0;
const rows = [];
for (const file of files) {
  const form = new FormData();
  form.append('file', new Blob([await fs.readFile(file)]), path.basename(file));
  form.append('resolution', options.resolution);
  form.append('quantize_k', options.colors);
  try {
    const response = await fetch(`${options.base}/api/compare`, { method: 'POST', body: form });
    const body = await response.json();
    if (!response.ok) throw new Error(body.detail || body.error || `HTTP ${response.status}`);
    const { sizeMismatch, row } = summarize(file, body);
    if (sizeMismatch) failures += 1;
    rows.push(row);
  } catch (error) {
    failures += 1;
    rows.push({
      file,
      size: 'ERROR',
      svg: error.message,
      rgb: '',
      alpha: '',
      significant: '',
      sharpMs: '',
      wasmMs: '',
    });
  }
}

console.log(formatTable(rows));
console.log(`\n${rows.length - failures}/${rows.length} images compared cleanly.`);
process.exitCode = failures ? 1 : 0;
