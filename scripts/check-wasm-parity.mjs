#!/usr/bin/env node
// Compare the Sharp and wasm-vips engines through a running local app:
//   node scripts/check-wasm-parity.mjs [--base http://localhost:3000] [--resolution 300] [--colors 6] [files...]
// Exits non-zero when an engine errors or the engines disagree on output size.
import fs from 'node:fs/promises';
import path from 'node:path';

const SUPPORTED = new Set(['.png', '.jpg', '.jpeg', '.webp', '.tif', '.tiff', '.gif', '.svg']);
const argv = process.argv.slice(2);
const options = { base: 'http://localhost:3000', resolution: '300', colors: '6' };
const files = [];
for (let index = 0; index < argv.length; index += 1) {
  const arg = argv[index];
  if (arg === '--base') options.base = argv[++index];
  else if (arg === '--resolution') options.resolution = argv[++index];
  else if (arg === '--colors') options.colors = argv[++index];
  else files.push(arg);
}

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
    const sharp = body.engines.sharp;
    const wasm = body.engines['wasm-vips'];
    if (sharp.error || wasm.error) throw new Error(sharp.error || wasm.error);
    const sizeMismatch = sharp.width !== wasm.width || sharp.height !== wasm.height;
    if (sizeMismatch) failures += 1;
    rows.push({
      file,
      size: `${sharp.width}x${sharp.height}${sizeMismatch ? ` vs ${wasm.width}x${wasm.height}` : ''}`,
      svg: body.svgIdentical ? 'identical' : 'differs',
      rgb: body.diff.sameDimensions ? body.diff.rgbMeanAbsError.toFixed(2) : 'n/a',
      alpha: body.diff.sameDimensions ? body.diff.alphaMeanAbsError.toFixed(2) : 'n/a',
      significant: body.diff.sameDimensions ? `${(body.diff.significantPixelRatio * 100).toFixed(2)}%` : 'n/a',
      sharpMs: sharp.traceMs,
      wasmMs: wasm.traceMs,
    });
  } catch (error) {
    failures += 1;
    rows.push({ file, size: 'ERROR', svg: error.message, rgb: '', alpha: '', significant: '', sharpMs: '', wasmMs: '' });
  }
}

const headers = ['file', 'size', 'svg', 'rgb', 'alpha', 'significant', 'sharpMs', 'wasmMs'];
const table = [headers, ...rows.map((row) => headers.map((header) => String(row[header] ?? '')))];
const widths = headers.map((_, column) => Math.max(...table.map((row) => row[column].length)));
for (const row of table) console.log(row.map((cell, column) => cell.padEnd(widths[column])).join('  '));
console.log(`\n${rows.length - failures}/${rows.length} images compared cleanly.`);
process.exitCode = failures ? 1 : 0;
