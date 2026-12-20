import { init as initPotrace, potrace } from './vendor/potrace-wasm.js';
let potraceReady = null;
function rgbKey(r, g, b) { return `${r >> 3},${g >> 3},${b >> 3}`; }

function createPalette(data, size, mode) {
  const histogram = new Map();
  for (let i = 0; i < data.length; i += 4) {
    if (data[i + 3] < 16) continue;
    const key = rgbKey(data[i], data[i + 1], data[i + 2]);
    const entry = histogram.get(key) || { weight: 0, r: 0, g: 0, b: 0 };
    entry.weight++; entry.r += data[i]; entry.g += data[i + 1]; entry.b += data[i + 2];
    histogram.set(key, entry);
  }
  const samples = [...histogram.values()].map((entry) => ({
    color: [Math.round(entry.r / entry.weight), Math.round(entry.g / entry.weight), Math.round(entry.b / entry.weight)],
    weight: entry.weight
  })).sort((a, b) => b.weight - a.weight);
  if (mode !== 'vivid' || samples.length <= size) return samples.slice(0, size).map((sample) => sample.color);
  const selected = [samples[0].color];
  while (selected.length < size) {
    let candidate = samples[0], bestScore = -1;
    for (const sample of samples) {
      let nearest = Infinity;
      for (const color of selected) {
        const dr = sample.color[0] - color[0], dg = sample.color[1] - color[1], db = sample.color[2] - color[2];
        nearest = Math.min(nearest, dr * dr + dg * dg + db * db);
      }
      const score = nearest * Math.sqrt(sample.weight);
      if (score > bestScore) { bestScore = score; candidate = sample; }
    }
    if (selected.some((color) => color[0] === candidate.color[0] && color[1] === candidate.color[1] && color[2] === candidate.color[2])) break;
    selected.push(candidate.color);
  }
  return selected;
}

function nearestColor(r, g, b, palette) {
  let best = 0, distance = Infinity;
  for (let i = 0; i < palette.length; i++) {
    const color = palette[i], dr = r - color[0], dg = g - color[1], db = b - color[2];
    const candidate = dr * dr + dg * dg + db * db;
    if (candidate < distance) { distance = candidate; best = i; }
  }
  return best;
}

function assignPalette(imageData, palette) {
  const { width, height, data } = imageData;
  const assignments = new Int16Array(width * height);
  // Cache by the same 5-bit color bucket used to build the palette: a
  // 1500px image has millions of pixels but only tens of thousands of keys.
  const cache = new Map();
  for (let pixel = 0, offset = 0; pixel < assignments.length; pixel++, offset += 4) {
    if (data[offset + 3] < 16) { assignments[pixel] = -1; continue; }
    const key = ((data[offset] >> 3) << 10) | ((data[offset + 1] >> 3) << 5) | (data[offset + 2] >> 3);
    let index = cache.get(key);
    if (index === undefined) {
      index = nearestColor(data[offset], data[offset + 1], data[offset + 2], palette);
      cache.set(key, index);
    }
    assignments[pixel] = index;
  }
  return assignments;
}

function edgePaletteIndex(assignments, width, height, paletteSize) {
  const counts = new Uint32Array(paletteSize);
  for (let x = 0; x < width; x++) {
    const top = assignments[x], bottom = assignments[(height - 1) * width + x];
    if (top >= 0) counts[top]++;
    if (bottom >= 0) counts[bottom]++;
  }
  for (let y = 1; y < height - 1; y++) {
    const left = assignments[y * width], right = assignments[y * width + width - 1];
    if (left >= 0) counts[left]++;
    if (right >= 0) counts[right]++;
  }
  let best = 0;
  for (let i = 1; i < counts.length; i++) if (counts[i] > counts[best]) best = i;
  return counts[best] < Math.max(width, height) * 0.15 ? -1 : best;
}

export async function traceLikeBackup(imageData, { colors, simplify, smoothing, paletteMode, removeBackground, monochrome }, onProgress = () => {}) {
  potraceReady ??= initPotrace();
  await potraceReady;
  const { width, height, data } = imageData;
  if (monochrome) {
    for (let i = 0; i < data.length; i += 4) {
      const gray = Math.round(data[i] * 0.299 + data[i + 1] * 0.587 + data[i + 2] * 0.114);
      data[i] = data[i + 1] = data[i + 2] = gray;
    }
  }
  const palette = createPalette(data, colors, monochrome ? 'balanced' : paletteMode);
  if (!palette.length) throw new Error('No visible image pixels were found.');
  const assignments = assignPalette(imageData, palette);
  const backgroundIndex = removeBackground ? edgePaletteIndex(assignments, width, height, palette.length) : -1;
  // Bucket pixels by layer once so each layer only touches its own pixels.
  const layerPixels = Array.from({ length: palette.length }, () => []);
  for (let pixel = 0; pixel < assignments.length; pixel += 1) {
    const layer = assignments[pixel];
    if (layer >= 0) layerPixels[layer].push(pixel);
  }
  const mask = new ImageData(width, height);
  for (let offset = 0; offset < mask.data.length; offset += 4) {
    mask.data[offset] = mask.data[offset + 1] = mask.data[offset + 2] = 255;
    mask.data[offset + 3] = 255;
  }
  const paths = [];
  const options = { pathonly: false, extractcolors: false, posterizelevel: 1, posterizationalgorithm: 0, turdsize: Math.max(1, simplify), opttolerance: Math.max(0.05, Math.min(1, smoothing / 100 || 0.2)) };
  let tracedLayers = 0;
  const layersToTrace = palette.length - (backgroundIndex >= 0 ? 1 : 0);
  for (let layer = 0; layer < palette.length; layer++) {
    if (layer === backgroundIndex) continue;
    onProgress(tracedLayers + 1, layersToTrace);
    // Yield with a timer: requestAnimationFrame never fires in hidden or headless tabs.
    await new Promise((resolve) => setTimeout(resolve, 0));
    const pixels = layerPixels[layer];
    for (const pixel of pixels) {
      const offset = pixel * 4;
      mask.data[offset] = mask.data[offset + 1] = mask.data[offset + 2] = 0;
    }
    const color = `#${palette[layer].map((value) => value.toString(16).padStart(2, '0')).join('')}`;
    const layerSvg = await potrace(mask, options);
    for (const pixel of pixels) {
      const offset = pixel * 4;
      mask.data[offset] = mask.data[offset + 1] = mask.data[offset + 2] = 255;
    }
    // Potrace emits one <path> per disconnected shape; keep every one.
    for (const match of layerSvg.matchAll(/<path\b[^>]*\bd="([^"]+)"[^>]*>/g)) {
      paths.push(`<path d="${match[1]}" fill="${color}" fill-rule="evenodd"/>`);
    }
    tracedLayers++;
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">${paths.join('')}</svg>`;
}
