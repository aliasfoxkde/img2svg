import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const surfaces = ["web", "cli", "server", "mcp"];

 test("all conversion surfaces reuse the single core settings model", async () => {
  const manifests = await Promise.all(
    surfaces.map((surface) => readFile(`crates/${surface}/Cargo.toml`, "utf8")),
  );
  for (const [index, manifest] of manifests.entries()) {
    assert.match(manifest, /^img2svg-core\.workspace\s*=\s*true$/m, `${surfaces[index]} must depend on img2svg-core`);
  }
  const [settings, ...frontendSources] = await Promise.all([
    readFile("crates/core/src/settings.rs", "utf8"),
    ...surfaces.map((surface) => readFile(`crates/${surface}/src/main.rs`, "utf8")),
  ]);
  assert.equal([...settings.matchAll(/pub struct Settings\b/g)].length, 1);
  for (const [index, source] of frontendSources.entries()) {
    assert.doesNotMatch(source, /\bstruct Settings\b/, `${surfaces[index]} must not shadow the core Settings type`);
  }
});

test("AAK keeps maintainability validation gates configured", async () => {
  const gates = await readFile("aak.gates.toml", "utf8");
  const blocks = gates.split(/\n(?=\[\[gate\]\])/);
  const block = (name) => blocks.find((candidate) => candidate.includes(`name = "${name}"`));
  assert.match(block("format"), /cargo fmt --all -- --check/);
  assert.match(block("lint"), /cargo clippy[\s\S]*?-D warnings/);
  assert.match(block("rust-test"), /cargo test/);
});
