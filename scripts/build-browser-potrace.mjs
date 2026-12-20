#!/usr/bin/env node
// Refresh the vendored Potrace WASM module and license from npm.
import { copyFile, mkdir } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const vendor = resolve(root, 'site/vendor');
await mkdir(vendor, { recursive: true });
await copyFile(resolve(root, 'node_modules/esm-potrace-wasm/dist/index.js'), resolve(vendor, 'potrace-wasm.js'));
await copyFile(resolve(root, 'node_modules/esm-potrace-wasm/LICENSE'), resolve(vendor, 'potrace-wasm-LICENSE.txt'));
console.log('Vendored Potrace WASM into site/vendor/.');
