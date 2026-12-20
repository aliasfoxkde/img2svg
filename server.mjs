import crypto from 'node:crypto';
import fs from 'node:fs/promises';
import path from 'node:path';
import zlib from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import express from 'express';
import multer from 'multer';
import JSZip from 'jszip';
import PDFDocument from 'pdfkit';
import sharp from 'sharp';
import { trace } from 'potrace';
import parseSvgPath from 'svg-path-parser';
import SVGtoPDF from 'svg-to-pdfkit';
import { ENGINE_NAMES, getEngine } from './engine/index.mjs';

const app = express();
const port = Number(process.env.PORT || 3000);
const host = process.env.HOST || '127.0.0.1';
const publicDir = path.dirname(fileURLToPath(import.meta.url));
const samplesDir = path.join(publicDir, 'samples');
const upload = multer({ storage: multer.memoryStorage(), limits: { fileSize: 10 * 1024 * 1024, files: 1 } });
const jobs = new Map();
let previousSampleId = null;
const JOB_TTL_MS = 60 * 60 * 1000;
const gzip = promisify(zlib.gzip);

app.disable('x-powered-by');
app.use(express.json({ limit: '32kb' }));

async function readSampleManifest() {
  return JSON.parse(await fs.readFile(path.join(samplesDir, 'manifest.json'), 'utf8'));
}

app.get('/api/samples', async (_req, res) => {
  res.setHeader('Cache-Control', 'no-store');
  return res.json(await readSampleManifest());
});
app.get('/api/sample', async (_req, res) => {
  const sampleManifest = await readSampleManifest();
  res.setHeader('Cache-Control', 'no-store');
  const choices = sampleManifest.filter((sample) => sample.id !== previousSampleId);
  const sample = choices[Math.floor(Math.random() * choices.length)] || sampleManifest[0];
  if (!sample) return fail(res, 404, 'No sample images are installed.');
  previousSampleId = sample.id;
  return res.json({ ...sample, imageUrl: `/api/samples/${encodeURIComponent(sample.id)}/image` });
});
app.get('/api/samples/:id/image', async (req, res) => {
  const sampleManifest = await readSampleManifest();
  const sample = sampleManifest.find((entry) => entry.id === req.params.id);
  if (!sample) return fail(res, 404, 'Sample image not found.');
  try {
    const content = await fs.readFile(path.join(samplesDir, sample.file));
    res.type(path.extname(sample.file));
    res.setHeader('Cache-Control', 'public, max-age=3600');
    return res.send(content);
  } catch (error) {
    console.error('sample image missing:', error);
    return fail(res, 404, 'Sample image file is missing.');
  }
});

function fail(res, status, error) {
  return res.status(status).json({ error, detail: error });
}

function boundedInt(value, fallback, min, max) {
  const number = Number.parseInt(value, 10);
  return Number.isFinite(number) ? Math.max(min, Math.min(max, number)) : fallback;
}

// Engines may return Buffer (Sharp) or plain Uint8Array (wasm-vips).
const asBuffer = (bytes) => (Buffer.isBuffer(bytes) ? bytes : Buffer.from(bytes));

function traceMask(buffer, options) {
  return new Promise((resolve, reject) => {
    trace(buffer, options, (error, svg) => error ? reject(error) : resolve(svg));
  });
}

function cleanupJobs() {
  const cutoff = Date.now() - JOB_TTL_MS;
  for (const [id, job] of jobs) if (job.createdAt < cutoff) jobs.delete(id);
}

function colorKey(r, g, b) {
  return `${r >> 3},${g >> 3},${b >> 3}`;
}

function hexColor([r, g, b]) {
  return `#${[r, g, b].map((value) => value.toString(16).padStart(2, '0')).join('')}`;
}

function paletteFor(pixels, channels, count, mode) {
  const histogram = new Map();
  for (let i = 0; i < pixels.length; i += channels) {
    if (channels === 4 && pixels[i + 3] < 16) continue;
    const key = colorKey(pixels[i], pixels[i + 1], pixels[i + 2]);
    const sample = histogram.get(key) || { weight: 0, red: 0, green: 0, blue: 0 };
    sample.weight += 1; sample.red += pixels[i]; sample.green += pixels[i + 1]; sample.blue += pixels[i + 2];
    histogram.set(key, sample);
  }
  const samples = [...histogram.entries()]
    .map(([_key, sample]) => ({
      color: [Math.round(sample.red / sample.weight), Math.round(sample.green / sample.weight), Math.round(sample.blue / sample.weight)],
      weight: sample.weight,
    }))
    .sort((a, b) => b.weight - a.weight);
  if (mode !== 'vivid' || samples.length <= count) return samples.slice(0, count).map((sample) => sample.color);

  const selected = [samples[0].color];
  while (selected.length < count) {
    let candidate = samples[0]; let bestScore = -1;
    for (const sample of samples) {
      let nearest = Infinity;
      for (const color of selected) {
        const dr = sample.color[0] - color[0]; const dg = sample.color[1] - color[1]; const db = sample.color[2] - color[2];
        nearest = Math.min(nearest, dr * dr + dg * dg + db * db);
      }
      const score = nearest * Math.sqrt(sample.weight);
      if (score > bestScore) { bestScore = score; candidate = sample; }
    }
    if (selected.includes(candidate.color)) break;
    selected.push(candidate.color);
  }
  return selected;
}

function closestColor(r, g, b, palette) {
  let best = palette[0];
  let distance = Infinity;
  for (const color of palette) {
    const dr = r - color[0]; const dg = g - color[1]; const db = b - color[2];
    const candidate = dr * dr + dg * dg + db * db;
    if (candidate < distance) { distance = candidate; best = color; }
  }
  return best;
}

async function buildColorSvg(input, { colors, simplify, smoothing, cleanup, resolution, paletteMode, removeBackground, monochrome, engine, engineSettings = {} }) {
  const { data: pixels, info } = await engine.decodeToRaw(input, {
    grayscale: monochrome,
    blurSigma: cleanup > 0 ? Math.min(3, cleanup * 0.3) : 0,
    maxDimension: resolution,
    kernel: engineSettings.kernel,
  });
  const palette = paletteFor(pixels, info.channels, colors, paletteMode);
  if (!palette.length) throw new Error('No visible image pixels were found.');

  const pixelCount = info.width * info.height;
  const outputPaths = [];
  const pixelData = Buffer.alloc(pixelCount * 4);
  const assignments = new Uint8Array(pixelCount);
  for (let p = 0, i = 0; p < pixelCount; p += 1, i += info.channels) {
    assignments[p] = info.channels === 4 && pixels[i + 3] < 16
      ? 255
      : palette.indexOf(closestColor(pixels[i], pixels[i + 1], pixels[i + 2], palette));
  }
  let backgroundIndex = -1;
  if (removeBackground) {
    const borderCounts = new Uint32Array(palette.length);
    for (let x = 0; x < info.width; x += 1) {
      for (const y of [0, info.height - 1]) {
        const index = assignments[y * info.width + x];
        if (index !== 255) borderCounts[index] += 1;
      }
    }
    for (let y = 1; y < info.height - 1; y += 1) {
      for (const x of [0, info.width - 1]) {
        const index = assignments[y * info.width + x];
        if (index !== 255) borderCounts[index] += 1;
      }
    }
    backgroundIndex = borderCounts.indexOf(Math.max(...borderCounts));
    const largestBorderRun = borderCounts[backgroundIndex];
    if (largestBorderRun < Math.max(info.width, info.height) * 0.15) backgroundIndex = -1;
  }

  for (let layer = 0; layer < palette.length; layer += 1) {
    if (layer === backgroundIndex) continue;
    const color = palette[layer];
    for (let p = 0; p < pixelCount; p += 1) {
      const match = assignments[p] === layer;
      const value = match ? 0 : 255;
      pixelData[p * 4] = value;
      pixelData[p * 4 + 1] = value;
      pixelData[p * 4 + 2] = value;
      pixelData[p * 4 + 3] = 255;
    }
    const mask = asBuffer(await engine.rawToPng(pixelData, info.width, info.height, 4, engineSettings));
    const maskSvg = await traceMask(mask, {
      turdSize: Math.max(1, simplify),
      optTolerance: Math.max(0.05, Math.min(1, smoothing / 100 || 0.2)),
      threshold: 128,
      color: hexColor(color),
      background: 'transparent',
    });
    const pathTags = maskSvg.match(/<path\b[^>]*\/?\s*>/g) || [];
    outputPaths.push(...pathTags);
  }

  return `<svg xmlns="http://www.w3.org/2000/svg" width="${info.width}" height="${info.height}" viewBox="0 0 ${info.width} ${info.height}">${outputPaths.join('')}</svg>`;
}

function pathsFromSvg(svg) {
  return [...svg.matchAll(/<path\b[^>]*\bd="([^"]+)"[^>]*\bfill="([^"]+)"[^>]*\/?\s*>/g)]
    .map((match) => ({ d: match[1], fill: match[2] }));
}

function createDxf(svg) {
  const { width, height } = svg.match(/<svg\b[^>]*>/)?.[0].match(/width="([\d.]+)"\s+height="([\d.]+)"/)
    ? { width: Number(RegExp.$1), height: Number(RegExp.$2) }
    : { width: 1000, height: 1000 };
  const lines = ['0', 'SECTION', '2', 'HEADER', '9', '$INSUNITS', '70', '4', '0', 'ENDSEC', '0', 'SECTION', '2', 'ENTITIES'];
  for (const pathData of pathsFromSvg(svg)) {
    let commands;
    try { commands = parseSvgPath(pathData.d); } catch { continue; }
    let current = [0, 0]; let start = [0, 0]; let points = [];
    const flush = () => {
      if (points.length < 2) { points = []; return; }
      lines.push('0', 'LWPOLYLINE', '8', '0', '90', String(points.length), '70', '0');
      for (const [x, y] of points) lines.push('10', String(x), '20', String(height - y));
      points = [];
    };
    for (const command of commands) {
      if (command.code === 'M') { flush(); current = [command.x, command.y]; start = current; points.push(current); }
      else if (command.code === 'L') { current = [command.x, command.y]; points.push(current); }
      else if (command.code === 'C') {
        const origin = current;
        const destination = [command.x, command.y];
        for (let step = 1; step <= 12; step += 1) {
          const t = step / 12; const u = 1 - t;
          points.push([
            u ** 3 * origin[0] + 3 * u ** 2 * t * command.x1 + 3 * u * t ** 2 * command.x2 + t ** 3 * destination[0],
            u ** 3 * origin[1] + 3 * u ** 2 * t * command.y1 + 3 * u * t ** 2 * command.y2 + t ** 3 * destination[1],
          ]);
        }
        current = destination;
      } else if (command.code === 'Z') { points.push(start); flush(); current = start; }
    }
    flush();
  }
  lines.push('0', 'ENDSEC', '0', 'EOF');
  return Buffer.from(`${lines.join('\n')}\n`);
}

function createEps(svg) {
  const match = svg.match(/<svg\b[^>]*viewBox="0 0 ([\d.]+) ([\d.]+)"/);
  const width = Number(match?.[1] || 1000); const height = Number(match?.[2] || 1000);
  const lines = [`%!PS-Adobe-3.0 EPSF-3.0`, `%%BoundingBox: 0 0 ${Math.ceil(width)} ${Math.ceil(height)}`, '1 setlinejoin 1 setlinecap'];
  for (const item of pathsFromSvg(svg)) {
    const hex = item.fill.slice(1);
    const red = Number.parseInt(hex.slice(0, 2), 16) / 255;
    const green = Number.parseInt(hex.slice(2, 4), 16) / 255;
    const blue = Number.parseInt(hex.slice(4, 6), 16) / 255;
    lines.push(`${red} ${green} ${blue} setrgbcolor`, 'newpath');
    let commands;
    try { commands = parseSvgPath(item.d); } catch { continue; }
    for (const c of commands) {
      if (c.code === 'M') lines.push(`${c.x} ${height - c.y} moveto`);
      else if (c.code === 'L') lines.push(`${c.x} ${height - c.y} lineto`);
      else if (c.code === 'C') lines.push(`${c.x1} ${height - c.y1} ${c.x2} ${height - c.y2} ${c.x} ${height - c.y} curveto`);
      else if (c.code === 'Z') lines.push('closepath');
    }
    lines.push('fill');
  }
  lines.push('showpage', '%%EOF');
  return Buffer.from(`${lines.join('\n')}\n`);
}

async function createPdf(svg) {
  const width = Number(svg.match(/viewBox="0 0 ([\d.]+)/)?.[1] || 900);
  const height = Number(svg.match(/viewBox="0 0 [\d.]+ ([\d.]+)/)?.[1] || 900);
  const document = new PDFDocument({ autoFirstPage: false, compress: true });
  const chunks = [];
  document.on('data', (chunk) => chunks.push(chunk));
  const finished = new Promise((resolve, reject) => { document.on('end', resolve); document.on('error', reject); });
  document.addPage({ size: [width, height], margin: 0 });
  SVGtoPDF(document, svg, 0, 0, { width, height, preserveAspectRatio: 'xMidYMid meet' });
  document.end();
  await finished;
  return Buffer.concat(chunks);
}

async function exportBuffer(job, format, engine, engineSettings = {}) {
  const type = format.toLowerCase().replace(/^\./, '');
  if (type === 'svg') return { buffer: Buffer.from(job.svg), mime: 'image/svg+xml' };
  if (type === 'svgz') return { buffer: await gzip(Buffer.from(job.svg)), mime: 'image/svg+xml' };
  if (type === 'pdf') return { buffer: await createPdf(job.svg), mime: 'application/pdf' };
  if (type === 'dxf') return { buffer: createDxf(job.svg), mime: 'application/dxf' };
  if (type === 'eps') return { buffer: createEps(job.svg), mime: 'application/postscript' };
  if (type === 'png') return { buffer: asBuffer(await engine.svgToRaster(Buffer.from(job.svg), 'png', engineSettings)), mime: 'image/png' };
  if (type === 'jpg' || type === 'jpeg') return { buffer: asBuffer(await engine.svgToRaster(Buffer.from(job.svg), 'jpeg', engineSettings)), mime: 'image/jpeg' };
  if (type === 'webp') return { buffer: asBuffer(await engine.svgToRaster(Buffer.from(job.svg), 'webp', engineSettings)), mime: 'image/webp' };
  if (type === 'tiff' || type === 'tif') return { buffer: asBuffer(await engine.svgToRaster(Buffer.from(job.svg), 'tiff', engineSettings)), mime: 'image/tiff' };
  throw new Error(`Unsupported export format: ${format}`);
}

function traceOptions(body = {}) {
  return {
    colors: boundedInt(body.quantize_k, 8, 2, 24),
    simplify: boundedInt(body.simplify, 2, 1, 12),
    smoothing: boundedInt(body.smoothing, 20, 1, 100),
    cleanup: boundedInt(body.cleanup, 0, 0, 10),
    resolution: boundedInt(body.resolution, 900, 400, 1500),
    paletteMode: body.palette_mode === 'vivid' ? 'vivid' : 'balanced',
    removeBackground: body.remove_background === 'true',
    monochrome: body.monochrome === 'true',
  };
}

function requestedEngine(value) {
  return value === 'wasm-vips' ? 'wasm-vips' : 'sharp';
}

const RESIZE_KERNELS = ['nearest', 'linear', 'cubic', 'mitchell', 'lanczos2', 'lanczos3'];

function optionsForEngine(body, name) {
  let all = {};
  try { all = JSON.parse(body?.engine_options || '{}') || {}; } catch { all = {}; }
  const raw = all?.[name] || {};
  return {
    kernel: RESIZE_KERNELS.includes(raw.kernel) ? raw.kernel : 'lanczos3',
    quality: boundedInt(raw.quality, 95, 1, 100),
    pngCompression: boundedInt(raw.png_compression, 6, 0, 9),
    svgScale: boundedInt(raw.svg_scale, 1, 1, 4),
  };
}

app.get('/api/engines', (_req, res) => res.json({ engines: ENGINE_NAMES, default: 'sharp' }));

app.post('/api/vectorize', upload.single('file'), async (req, res) => {
  try {
    cleanupJobs();
    if (!req.file) return fail(res, 400, 'Choose an image to convert.');
    const engineName = requestedEngine(req.body?.engine);
    const engine = await getEngine(engineName);
    const engineSettings = optionsForEngine(req.body, engineName);
    const metadata = await engine.metadata(req.file.buffer);
    if (!metadata.width || !metadata.height) return fail(res, 415, 'The uploaded file is not a supported image.');
    if (metadata.width * metadata.height > 40_000_000) return fail(res, 413, 'Image dimensions exceed the 40 megapixel limit.');
    if (req.query.classify === '1') return res.json({ imageType: 'artwork', photoScore: 0 });

    const svg = await buildColorSvg(req.file.buffer, { ...traceOptions(req.body), engine, engineSettings });
    const [result, preview] = await Promise.all([
      new JSZip().file('output.svg', svg).file('preview.svg', svg).generateAsync({ type: 'nodebuffer', compression: 'DEFLATE' }),
      asBuffer(await engine.svgToRaster(Buffer.from(svg), 'png', engineSettings)),
    ]);
    const jobId = crypto.randomUUID();
    jobs.set(jobId, { result, svg, preview, engine: engineName, engineSettings, createdAt: Date.now() });
    return res.json({ jobId, imageType: 'artwork', photoScore: 0, engine: engineName });
  } catch (error) {
    console.error('vectorize failed:', error);
    return fail(res, 422, 'Could not read or trace this image. Try a PNG, JPEG, or WebP file.');
  }
});

app.get('/api/vectorize', async (req, res) => {
  cleanupJobs();
  const job = jobs.get(String(req.query.job || ''));
  if (!job) return fail(res, 404, 'This conversion expired. Please run it again.');
  if (req.query.preview === 'svg') {
    res.setHeader('Content-Type', 'image/svg+xml; charset=utf-8');
    res.setHeader('Content-Disposition', 'inline; filename="vectorized.svg"');
    return res.send(job.svg);
  }
  if (req.query.download === 'svg' || req.query.format === 'svg') {
    res.setHeader('Content-Type', 'image/svg+xml; charset=utf-8');
    res.setHeader('Content-Disposition', 'attachment; filename="vectorized.svg"');
    return res.send(job.svg);
  }
  if (req.query.preview === '1') {
    res.setHeader('Content-Type', 'image/png');
    return res.send(job.preview);
  }
  res.setHeader('Content-Type', 'application/zip');
  res.setHeader('Content-Disposition', 'inline; filename="vector-result.zip"');
  return res.send(job.result);
});

app.post('/api/convert', async (req, res) => {
  try {
    cleanupJobs();
    const job = jobs.get(String(req.body?.jobId || ''));
    if (!job) return fail(res, 404, 'This conversion expired. Please run it again.');
    const format = String(req.body?.format || '').toLowerCase();
    const engineName = requestedEngine(req.body?.engine || job.engine);
    const engine = await getEngine(engineName);
    const engineSettings = req.body?.engine_options ? optionsForEngine(req.body, engineName) : (job.engineSettings || optionsForEngine({}, engineName));
    const { buffer, mime } = await exportBuffer(job, format, engine, engineSettings);
    res.setHeader('Content-Type', mime);
    res.setHeader('Content-Disposition', `attachment; filename="vectorized.${format}"`);
    return res.send(buffer);
  } catch (error) {
    return fail(res, 400, error.message || 'Could not export this file.');
  }
});

function svgMetrics(svg) {
  const root = svg.match(/<svg\b[^>]*>/)?.[0] || '';
  const paths = svg.match(/<path\b[^>]*\/?\s*>/g) || [];
  const fills = new Set(paths.map((tag) => tag.match(/\bfill="([^"]+)"/)?.[1]).filter(Boolean));
  return {
    width: Number(root.match(/\bwidth="([\d.]+)"/)?.[1]) || 0,
    height: Number(root.match(/\bheight="([\d.]+)"/)?.[1]) || 0,
    pathCount: paths.length,
    layerColors: fills.size,
  };
}

async function pixelDiff(pngA, pngB) {
  const [a, b] = await Promise.all(
    [pngA, pngB].map((png) => sharp(asBuffer(png)).ensureAlpha().raw().toBuffer({ resolveWithObject: true })),
  );
  if (a.info.width !== b.info.width || a.info.height !== b.info.height) {
    return {
      sameDimensions: false,
      sharp: { width: a.info.width, height: a.info.height },
      wasmVips: { width: b.info.width, height: b.info.height },
    };
  }
  let rgbTotal = 0; let alphaTotal = 0; let maxDelta = 0; let changed = 0; let significant = 0;
  for (let i = 0; i < a.data.length; i += 4) {
    let pixelDelta = 0;
    for (let channel = 0; channel < 3; channel += 1) {
      const delta = Math.abs(a.data[i + channel] - b.data[i + channel]);
      pixelDelta = Math.max(pixelDelta, delta);
      rgbTotal += delta;
    }
    const alphaDelta = Math.abs(a.data[i + 3] - b.data[i + 3]);
    pixelDelta = Math.max(pixelDelta, alphaDelta);
    alphaTotal += alphaDelta;
    if (pixelDelta > maxDelta) maxDelta = pixelDelta;
    if (pixelDelta > 0) changed += 1;
    if (pixelDelta > 8) significant += 1;
  }
  const pixels = a.info.width * a.info.height;
  return {
    sameDimensions: true,
    width: a.info.width,
    height: a.info.height,
    meanAbsError: (rgbTotal + alphaTotal) / (pixels * 4),
    rgbMeanAbsError: rgbTotal / (pixels * 3),
    alphaMeanAbsError: alphaTotal / pixels,
    maxChannelDelta: maxDelta,
    changedPixelRatio: changed / pixels,
    significantPixelRatio: significant / pixels,
  };
}

app.post('/api/compare', upload.single('file'), async (req, res) => {
  try {
    if (!req.file) return fail(res, 400, 'Choose an image to compare.');
    const options = traceOptions(req.body);
    const results = {};
    for (const name of ENGINE_NAMES) {
      try {
        const engine = await getEngine(name);
        const engineSettings = optionsForEngine(req.body, name);
        const started = performance.now();
        const svg = await buildColorSvg(req.file.buffer, { ...options, engine, engineSettings });
        const traceMs = performance.now() - started;
        const renderStarted = performance.now();
        const png = await engine.svgToRaster(Buffer.from(svg), 'png', engineSettings);
        results[name] = {
          ...svgMetrics(svg),
          options: engineSettings,
          traceMs: Math.round(traceMs),
          renderMs: Math.round(performance.now() - renderStarted),
          svgBytes: Buffer.byteLength(svg),
          pngBytes: png.length,
          svg,
          png,
        };
      } catch (error) {
        results[name] = { error: error.message || String(error) };
      }
    }
    const svgIdentical = Boolean(results.sharp?.svg) && results.sharp.svg === results['wasm-vips']?.svg;
    const diff = results.sharp?.png && results['wasm-vips']?.png
      ? await pixelDiff(results.sharp.png, results['wasm-vips'].png)
      : { sameDimensions: false, error: 'One engine did not produce a preview.' };
    for (const result of Object.values(results)) { delete result.png; delete result.svg; }
    return res.json({ svgIdentical, diff, engines: results });
  } catch (error) {
    console.error('compare failed:', error);
    return fail(res, 422, 'Could not compare engines for this image.');
  }
});

app.post('/api/track', (_req, res) => res.status(204).end());

app.use((error, _req, res, _next) => {
  if (error instanceof multer.MulterError && error.code === 'LIMIT_FILE_SIZE') return fail(res, 413, 'Images must be 10 MB or smaller.');
  console.error('request failed:', error);
  return fail(res, 400, 'Invalid request.');
});

app.use('/api', (_req, res) => fail(res, 404, 'API endpoint not found.'));

app.use('/assets', express.static(path.join(publicDir, 'assets')));
app.use('/vendor', express.static(path.join(publicDir, 'site', 'vendor')));
app.use('/fonts', express.static(path.join(publicDir, 'fonts')));
app.get(['/dashboard', '/dashboard/'], (_req, res) => res.sendFile(path.join(publicDir, 'local-dashboard.html')));
app.get('/dash.html', (_req, res) => res.sendFile(path.join(publicDir, 'local-dashboard.html')));
app.get('*splat', (_req, res) => res.sendFile(path.join(publicDir, 'local-dashboard.html')));

app.listen(port, host, () => console.log(`VectorAI local app listening at http://localhost:${port}`));
