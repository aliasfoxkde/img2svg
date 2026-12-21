// Pure helpers for the engine parity check, kept separate so they can be tested.

export const SUPPORTED = new Set(['.png', '.jpg', '.jpeg', '.webp', '.tif', '.tiff', '.gif', '.svg']);

export const HEADERS = ['file', 'size', 'svg', 'rgb', 'alpha', 'significant', 'sharpMs', 'wasmMs'];

export const DEFAULT_OPTIONS = { base: 'http://localhost:3000', resolution: '300', colors: '6' };

export function parseArgs(argv, defaults = DEFAULT_OPTIONS) {
  const options = { ...defaults };
  const files = [];
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === '--base') options.base = argv[++index];
    else if (arg === '--resolution') options.resolution = argv[++index];
    else if (arg === '--colors') options.colors = argv[++index];
    else files.push(arg);
  }
  return { options, files };
}

export function summarize(file, body) {
  const sharp = body.engines.sharp;
  const wasm = body.engines['wasm-vips'];
  if (sharp.error || wasm.error) throw new Error(sharp.error || wasm.error);
  const sizeMismatch = sharp.width !== wasm.width || sharp.height !== wasm.height;
  const diff = body.diff;
  return {
    sizeMismatch,
    row: {
      file,
      size: `${sharp.width}x${sharp.height}${sizeMismatch ? ` vs ${wasm.width}x${wasm.height}` : ''}`,
      svg: body.svgIdentical ? 'identical' : 'differs',
      rgb: diff.sameDimensions ? diff.rgbMeanAbsError.toFixed(2) : 'n/a',
      alpha: diff.sameDimensions ? diff.alphaMeanAbsError.toFixed(2) : 'n/a',
      significant: diff.sameDimensions ? `${(diff.significantPixelRatio * 100).toFixed(2)}%` : 'n/a',
      sharpMs: sharp.traceMs,
      wasmMs: wasm.traceMs,
    },
  };
}

export function formatTable(rows, headers = HEADERS) {
  const table = [headers, ...rows.map((row) => headers.map((header) => String(row[header] ?? '')))];
  const widths = headers.map((_, column) => Math.max(...table.map((row) => row[column].length)));
  return table
    .map((row) => row.map((cell, column) => cell.padEnd(widths[column])).join('  ').trimEnd())
    .join('\n');
}
