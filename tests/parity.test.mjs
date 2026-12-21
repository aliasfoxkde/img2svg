import test from 'node:test';
import assert from 'node:assert/strict';
import { parseArgs, summarize, formatTable, DEFAULT_OPTIONS } from '../scripts/parity-lib.mjs';

test('parseArgs keeps defaults and collects files in order', () => {
  assert.deepEqual(parseArgs(['a.png', 'b.jpg']), {
    options: { ...DEFAULT_OPTIONS },
    files: ['a.png', 'b.jpg'],
  });
});

test('parseArgs applies flag overrides', () => {
  const { options } = parseArgs(['--base', 'http://localhost:9', '--colors', '4', 'x.png']);
  assert.equal(options.base, 'http://localhost:9');
  assert.equal(options.colors, '4');
  assert.equal(options.resolution, DEFAULT_OPTIONS.resolution);
});

test('summarize flags size mismatches and formats metrics', () => {
  const body = {
    engines: {
      sharp: { width: 10, height: 20, traceMs: 5 },
      'wasm-vips': { width: 10, height: 21, traceMs: 6 },
    },
    svgIdentical: false,
    diff: { sameDimensions: true, rgbMeanAbsError: 1.234, alphaMeanAbsError: 0, significantPixelRatio: 0.0123 },
  };
  const { sizeMismatch, row } = summarize('x.png', body);
  assert.equal(sizeMismatch, true);
  assert.equal(row.size, '10x20 vs 10x21');
  assert.equal(row.svg, 'differs');
  assert.equal(row.rgb, '1.23');
  assert.equal(row.significant, '1.23%');
});

test('summarize reports n/a when dimensions differ', () => {
  const body = {
    engines: { sharp: { width: 1, height: 1, traceMs: 1 }, 'wasm-vips': { width: 2, height: 1, traceMs: 1 } },
    svgIdentical: false,
    diff: { sameDimensions: false },
  };
  assert.equal(summarize('x.png', body).row.rgb, 'n/a');
});

test('summarize throws on engine errors', () => {
  assert.throws(
    () => summarize('x.png', { engines: { sharp: { error: 'boom' }, 'wasm-vips': {} } }),
    /boom/,
  );
});

test('formatTable pads columns', () => {
  const text = formatTable([{ file: 'a.png', size: '1x1' }], ['file', 'size']);
  assert.equal(text, 'file   size\na.png  1x1');
});
