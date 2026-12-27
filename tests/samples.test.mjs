import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../crates/web/samples");

function sampleAssets(directory = root) {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const path = resolve(directory, entry.name);
    if (entry.isDirectory()) return sampleAssets(path);
    return [path.slice(root.length + 1).replaceAll("\\", "/")];
  });
}

test("every web sample is listed once and every listed sample file exists", () => {
  const manifest = JSON.parse(readFileSync(resolve(root, "manifest.json"), "utf8"));
  const assets = sampleAssets(root).filter((path) => path !== "manifest.json" && path !== "README.md");
  const ids = manifest.map((sample) => sample.id);
  const files = manifest.map((sample) => sample.file);

  assert.ok(manifest.length > 0, "sample manifest is empty");
  assert.equal(new Set(ids).size, ids.length, "sample IDs must be unique");
  assert.equal(new Set(files).size, files.length, "sample file paths must be unique");
  assert.deepEqual(files.filter((path) => !assets.includes(path)), []);
  assert.deepEqual(assets.filter((path) => !files.includes(path)), []);
  for (const sample of manifest) {
    assert.equal(typeof sample.name, "string", `${sample.id} is missing a display name`);
    assert.equal(typeof sample.category, "string", `${sample.id} is missing a category`);
    assert.ok(statSync(resolve(root, sample.file)).size > 0, `${sample.id} is empty`);
  }
});
