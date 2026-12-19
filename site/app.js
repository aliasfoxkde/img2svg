const $ = (id) => document.getElementById(id);
const defaults = { colors: 8, resolution: 900, smooth: 20, simplify: 2, cleanup: 0 };
const presets = {
  fast: { colors: 5, resolution: 600, smooth: 40, simplify: 5, cleanup: 0 },
  balanced: defaults,
  detailed: { colors: 18, resolution: 1400, smooth: 10, simplify: 1, cleanup: 1 }
};
let selectedFile = null;
let originalUrl = null;
let previewUrl = null;
let previousSampleId = null;
let sampleManifest = [];

function setStatus(message, error = false) {
  $('status').textContent = message;
  $('status').style.color = error ? '#f87171' : '#fbbf24';
}

function applySettings(settings = {}) {
  const ids = { quantize_k: 'colors', resolution: 'resolution', smoothing: 'smooth', simplify: 'simplify', cleanup: 'cleanup', palette_mode: 'paletteMode' };
  for (const [key, id] of Object.entries(ids)) if (settings[key] !== undefined) $(id).value = String(settings[key]);
  if (settings.remove_background !== undefined) $('removeBackground').checked = Boolean(settings.remove_background);
  if (settings.monochrome !== undefined) $('monochrome').checked = Boolean(settings.monochrome);
  refreshControls();
}

function refreshControls() {
  $('colorsValue').textContent = $('colors').value;
  $('resolutionValue').textContent = `${$('resolution').value} px`;
  $('smoothValue').textContent = $('smooth').value;
  $('simplifyValue').textContent = $('simplify').value;
  $('cleanupValue').textContent = $('cleanup').value;
  $('estimate').textContent = `${$('colors').value} color layers · ${$('resolution').value}px tracing · more layers and pixels take longer`;
  document.querySelectorAll('.preset').forEach((button) => button.classList.remove('active'));
}

function choose(file) {
  if (!file) return;
  const imageFile = file.type.startsWith('image/') || /\.(avif|gif|jpe?g|png|svg|tiff?)$/i.test(file.name);
  if (!imageFile) return setStatus('Choose a supported image file.', true);
  if (file.size > 10 * 1024 * 1024) return setStatus('Images must be 10 MB or smaller.', true);
  selectedFile = file;
  if (originalUrl) URL.revokeObjectURL(originalUrl);
  originalUrl = URL.createObjectURL(file);
  $('sourceName').textContent = `${file.name} · ${(file.size / 1024 / 1024).toFixed(2)} MB`;
  $('drop').innerHTML = `<span><img class="thumb" src="${originalUrl}" alt="Selected source image"><strong>${file.name.replace(/[&<>"']/g, '')}</strong><small>Click to choose a different image</small><input id="file" type="file" accept="image/*,.avif,.gif,.tif,.tiff"></span>`;
  $('file').addEventListener('change', (event) => choose(event.target.files[0]));
  $('trace').disabled = false;
  $('downloads').classList.add('hidden');
  setStatus('');
}

async function loadRandomSample() {
  const button = $('sample');
  button.disabled = true;
  setStatus('Loading a random sample…');
  try {
    if (!sampleManifest.length) {
      const response = await fetch('./samples/manifest.json');
      if (!response.ok) throw new Error('Sample list could not be loaded.');
      sampleManifest = await response.json();
    }
    const choices = sampleManifest.filter((item) => item.id !== previousSampleId);
    const sample = choices[Math.floor(Math.random() * choices.length)] || sampleManifest[0];
    previousSampleId = sample.id;
    const response = await fetch(`./samples/${sample.file.split('/').map(encodeURIComponent).join('/')}`);
    if (!response.ok) throw new Error('Sample image could not be loaded.');
    const blob = await response.blob();
    const filename = sample.file.split('/').pop();
    const type = response.headers.get('content-type') || blob.type || (filename.toLowerCase().endsWith('.svg') ? 'image/svg+xml' : 'image/jpeg');
    choose(new File([blob], filename, { type }));
    applySettings(sample.settings);
    $('sourceName').textContent = `${sample.name} · ${sample.category}`;
    setStatus(`${sample.description} Recommended settings loaded.`);
  } catch (error) { setStatus(error.message || 'Could not load a sample image.', true); }
  finally { button.disabled = false; }
}

function removeEdgeBackground(imageData) {
  const { width, height, data } = imageData;
  const count = width * height;
  const seen = new Uint8Array(count);
  const queue = new Int32Array(count);
  const edges = [];
  for (let x = 0; x < width; x++) edges.push(x, (height - 1) * width + x);
  for (let y = 1; y < height - 1; y++) edges.push(y * width, y * width + width - 1);
  let r = 0, g = 0, b = 0;
  for (const i of edges) { r += data[i * 4]; g += data[i * 4 + 1]; b += data[i * 4 + 2]; }
  r /= edges.length; g /= edges.length; b /= edges.length;
  let head = 0, tail = 0;
  const add = (i) => { if (i >= 0 && i < count && !seen[i]) { seen[i] = 1; queue[tail++] = i; } };
  for (const i of edges) add(i);
  while (head < tail) {
    const i = queue[head++], offset = i * 4;
    const delta = Math.abs(data[offset] - r) + Math.abs(data[offset + 1] - g) + Math.abs(data[offset + 2] - b);
    if (delta > 72) continue;
    data[offset + 3] = 0;
    const x = i % width;
    if (x) add(i - 1);
    if (x + 1 < width) add(i + 1);
    if (i >= width) add(i - width);
    if (i + width < count) add(i + width);
  }
  return { r, g, b };
}

function buildPalette(size, monochrome, imageData, removeBackground, vivid, backgroundColor) {
  let palette;
  if (monochrome) {
    palette = Array.from({ length: size }, (_, index) => {
      const shade = Math.round((index / (size - 1)) * 255);
      return { r: shade, g: shade, b: shade, a: 255 };
    });
  } else if (removeBackground) {
    palette = vivid
      ? ImageTracer.samplepalette(size, imageData)
      : ImageTracer.samplepalette2(size, imageData);
  }
  if (removeBackground) palette.push({ r: Math.round(backgroundColor.r), g: Math.round(backgroundColor.g), b: Math.round(backgroundColor.b), a: 0 });
  return palette;
}

async function decodeImageFile(file) {
  const isSvg = file.type === 'image/svg+xml' || /\.svg$/i.test(file.name);
  if (!isSvg && typeof createImageBitmap === 'function') {
    try {
      const bitmap = await createImageBitmap(file);
      return {
        width: bitmap.width,
        height: bitmap.height,
        draw: (context, width, height) => context.drawImage(bitmap, 0, 0, width, height),
        close: () => bitmap.close()
      };
    } catch {}
  }

  const url = URL.createObjectURL(file);
  const image = new Image();
  image.src = url;
  try {
    await image.decode();
    return {
      width: image.naturalWidth,
      height: image.naturalHeight,
      draw: (context, width, height) => context.drawImage(image, 0, 0, width, height),
      close: () => URL.revokeObjectURL(url)
    };
  } catch (error) {
    URL.revokeObjectURL(url);
    throw new Error(error.message || 'The source image could not be decoded.');
  }
}

function updateCompare(value) {
  $('beforeClip').style.width = `${value}%`;
  $('compareLine').style.left = `${value}%`;
}

function setPreviewZoom(value) {
  const zoom = Number(value) || 1;
  $('compare').style.setProperty('--zoom', zoom);
  $('compare').classList.toggle('zoomed', zoom > 1);
  $('compare').classList.toggle('pan-ready', zoom > 1);
  $('compare').style.setProperty('--pan-x', '0px');
  $('compare').style.setProperty('--pan-y', '0px');
}

function readHistory() {
  try { return JSON.parse(localStorage.getItem('img2svg-history') || '[]'); } catch { return []; }
}

function saveToHistory(svg) {
  const item = { name: selectedFile?.name || 'Image', created: Date.now(), svg };
  if (svg.length <= 750000) {
    let items = [item, ...readHistory().filter((entry) => entry.name !== item.name)].slice(0, 8);
    while (items.reduce((sum, entry) => sum + entry.svg.length, 0) > 3000000) items.pop();
    try { localStorage.setItem('img2svg-history', JSON.stringify(items)); } catch {}
  }
  renderHistory();
}

function renderHistory() {
  const list = $('historyList'), items = readHistory();
  list.replaceChildren();
  if (!items.length) { list.innerHTML = '<span class="history-empty">No saved traces yet</span>'; return; }
  for (const item of items) {
    const button = document.createElement('button'); button.type = 'button'; button.className = 'history-entry';
    const thumb = document.createElement('img'); thumb.className = 'history-thumb'; thumb.alt = ''; thumb.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(item.svg)}`;
    const details = document.createElement('span'); details.style.minWidth = '0';
    const title = document.createElement('span'); title.className = 'history-title'; title.textContent = item.name;
    const time = document.createElement('span'); time.className = 'history-time'; time.textContent = new Date(item.created).toLocaleString();
    details.append(title, time); button.append(thumb, details);
    button.addEventListener('click', () => {
      if (previewUrl) URL.revokeObjectURL(previewUrl);
      previewUrl = URL.createObjectURL(new Blob([item.svg], { type: 'image/svg+xml' }));
      $('afterImage').src = previewUrl; $('beforeImage').removeAttribute('src');
      $('empty').classList.add('hidden'); $('compare').classList.remove('hidden'); $('compare').classList.add('history-view');
      setPreviewZoom($('previewZoom').value); $('downloads').classList.remove('hidden'); $('downloads').dataset.svg = item.svg; $('previewSvg').href = previewUrl; $('trace').disabled = true;
      setStatus(`Loaded ${item.name} from device history.`);
    });
    list.append(button);
  }
}

let panStart = null;
$('compare').addEventListener('pointerdown', (event) => {
  if (event.button !== 1 || Number($('previewZoom').value) <= 1) return;
  event.preventDefault();
  panStart = { x: event.clientX, y: event.clientY, panX: Number.parseFloat($('compare').style.getPropertyValue('--pan-x')) || 0, panY: Number.parseFloat($('compare').style.getPropertyValue('--pan-y')) || 0 };
  $('compare').classList.add('panning');
  $('compare').setPointerCapture(event.pointerId);
});
$('compare').addEventListener('pointermove', (event) => {
  if (!panStart) return;
  $('compare').style.setProperty('--pan-x', `${panStart.panX + event.clientX - panStart.x}px`);
  $('compare').style.setProperty('--pan-y', `${panStart.panY + event.clientY - panStart.y}px`);
});
const stopPanning = () => { panStart = null; $('compare').classList.remove('panning'); };
$('compare').addEventListener('pointerup', stopPanning);
$('compare').addEventListener('pointercancel', stopPanning);
$('compare').addEventListener('auxclick', (event) => { if (event.button === 1) event.preventDefault(); });

async function traceImage() {
  if (!selectedFile) return;
  $('trace').disabled = true;
  $('downloads').classList.add('hidden');
  setStatus('Tracing in your browser…');
  try {
    const decoded = await decodeImageFile(selectedFile);
    const scale = Math.min(1, Number($('resolution').value) / Math.max(decoded.width, decoded.height));
    const width = Math.max(1, Math.round(decoded.width * scale));
    const height = Math.max(1, Math.round(decoded.height * scale));
    const canvas = document.createElement('canvas');
    canvas.width = width; canvas.height = height;
    const context = canvas.getContext('2d', { willReadFrequently: true });
    decoded.draw(context, width, height);
    decoded.close();
    const imageData = context.getImageData(0, 0, width, height);
    if ($('monochrome').checked) {
      for (let i = 0; i < imageData.data.length; i += 4) {
        const gray = Math.round(imageData.data[i] * 0.299 + imageData.data[i + 1] * 0.587 + imageData.data[i + 2] * 0.114);
        imageData.data[i] = imageData.data[i + 1] = imageData.data[i + 2] = gray;
      }
    }
    const removeBackground = $('removeBackground').checked;
    const backgroundColor = removeBackground ? removeEdgeBackground(imageData) : null;
    const smooth = Number($('smooth').value);
    const svg = ImageTracer.imagedataToSVG(imageData, {
      numberofcolors: Number($('colors').value),
      colorsampling: $('paletteMode').value === 'vivid' ? 1 : 2,
      colorquantcycles: 3,
      pal: buildPalette(Number($('colors').value), $('monochrome').checked, imageData, removeBackground, $('paletteMode').value === 'vivid', backgroundColor),
      ltres: Math.max(0.1, smooth / 25),
      qtres: Math.max(0.1, smooth / 25),
      pathomit: Math.max(0, Number($('simplify').value) - 1),
      blurradius: Number($('cleanup').value) * 0.45,
      blurdelta: 24,
      scale: 1,
      roundcoords: 2,
      viewbox: true,
      desc: false
    });
    if (previewUrl) URL.revokeObjectURL(previewUrl);
    previewUrl = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
    $('compare').classList.remove('history-view');
    $('afterImage').src = previewUrl;
    $('beforeImage').src = originalUrl;
    $('empty').classList.add('hidden');
    $('compare').classList.remove('hidden');
    const resizeCompare = () => $('beforeImage').style.width = `${$('compare').clientWidth}px`;
    resizeCompare();
    window.compareResizeObserver?.disconnect();
    window.compareResizeObserver = new ResizeObserver(resizeCompare);
    window.compareResizeObserver.observe($('compare'));
    updateCompare($('compareSlider').value);
    setPreviewZoom($('previewZoom').value);
    $('downloads').classList.remove('hidden');
    $('downloads').dataset.svg = svg;
    $('previewSvg').href = previewUrl;
    saveToHistory(svg);
    $('trace').disabled = false;
    setStatus('Trace complete. Choose an export format to download.');
  } catch (error) {
    setStatus(error.message || 'The image could not be traced in this browser.', true);
  } finally { $('trace').disabled = false; }
}

function downloadBlob(blob, filename) {
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url; link.download = filename; link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function svgRoot(svg) {
  const document = new DOMParser().parseFromString(svg, 'image/svg+xml');
  if (document.querySelector('parsererror')) throw new Error('The traced SVG could not be read.');
  return document.documentElement;
}

function svgSize(root) {
  const viewBox = root.getAttribute('viewBox')?.trim().split(/[\s,]+/).map(Number);
  const width = viewBox?.[2] || Number.parseFloat(root.getAttribute('width')) || 900;
  const height = viewBox?.[3] || Number.parseFloat(root.getAttribute('height')) || 900;
  return { width, height };
}

async function svgCanvas(svg, flatten = false, scale = 1) {
  const url = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
  const image = new Image();
  image.src = url;
  try {
    await image.decode();
    const canvas = document.createElement('canvas');
    const pixels = image.naturalWidth * image.naturalHeight * scale * scale;
    if (pixels > 64000000) throw new Error('That scale would exceed the 64 megapixel export limit. Choose a smaller scale or lower trace resolution.');
    canvas.width = image.naturalWidth * scale;
    canvas.height = image.naturalHeight * scale;
    const context = canvas.getContext('2d', { willReadFrequently: true });
    if (flatten) { context.fillStyle = '#fff'; context.fillRect(0, 0, canvas.width, canvas.height); }
    context.drawImage(image, 0, 0, canvas.width, canvas.height);
    return canvas;
  } finally { URL.revokeObjectURL(url); }
}

function canvasBlob(canvas, type, quality) {
  return new Promise((resolve, reject) => canvas.toBlob(
    (blob) => blob ? resolve(blob) : reject(new Error(`${type} export is not supported by this browser.`)),
    type,
    quality
  ));
}

function tiffBlob(imageData) {
  const { width, height, data } = imageData;
  const entries = 11;
  const ifdOffset = 8;
  const bitsOffset = ifdOffset + 2 + entries * 12 + 4;
  const pixelOffset = bitsOffset + 8;
  const buffer = new ArrayBuffer(pixelOffset + data.length);
  const view = new DataView(buffer);
  const bytes = new Uint8Array(buffer);
  bytes[0] = 0x49; bytes[1] = 0x49;
  view.setUint16(2, 42, true);
  view.setUint32(4, ifdOffset, true);
  view.setUint16(ifdOffset, entries, true);
  let offset = ifdOffset + 2;
  const entry = (tag, type, count, value, short = false) => {
    view.setUint16(offset, tag, true);
    view.setUint16(offset + 2, type, true);
    view.setUint32(offset + 4, count, true);
    if (short) view.setUint16(offset + 8, value, true);
    else view.setUint32(offset + 8, value, true);
    offset += 12;
  };
  entry(256, 4, 1, width);
  entry(257, 4, 1, height);
  entry(258, 3, 4, bitsOffset);
  entry(259, 3, 1, 1, true);
  entry(262, 3, 1, 2, true);
  entry(273, 4, 1, pixelOffset);
  entry(277, 3, 1, 4, true);
  entry(278, 4, 1, height);
  entry(279, 4, 1, data.length);
  entry(284, 3, 1, 1, true);
  entry(338, 3, 1, 2, true);
  view.setUint32(offset, 0, true);
  for (let i = 0; i < 4; i += 1) view.setUint16(bitsOffset + i * 2, 8, true);
  bytes.set(data, pixelOffset);
  return new Blob([buffer], { type: 'image/tiff' });
}

function parsePathData(pathData) {
  const tokens = pathData.match(/[a-zA-Z]|[-+]?(?:\d*\.\d+|\d+\.?\d*)(?:e[-+]?\d+)?/gi) || [];
  const counts = { M: 2, L: 2, H: 1, V: 1, C: 6, S: 4, Q: 4, T: 2, A: 7 };
  const segments = [];
  let index = 0, command = '', x = 0, y = 0, startX = 0, startY = 0;
  let previous = '', controlX = 0, controlY = 0;
  while (index < tokens.length) {
    if (/^[a-z]$/i.test(tokens[index])) command = tokens[index++];
    if (!command) throw new Error('Unsupported SVG path data.');
    const upper = command.toUpperCase(), relative = command !== upper;
    if (upper === 'Z') {
      segments.push({ type: 'Z' }); x = startX; y = startY; previous = upper; command = '';
      continue;
    }
    const count = counts[upper];
    if (!count || index + count > tokens.length || /^[a-z]$/i.test(tokens[index])) throw new Error('Unsupported SVG path data.');
    const values = tokens.slice(index, index + count).map(Number);
    if (values.some((value) => !Number.isFinite(value))) throw new Error('Invalid SVG path data.');
    index += count;
    const point = (px, py) => [relative ? x + px : px, relative ? y + py : py];
    if (upper === 'M' || upper === 'L' || upper === 'T') {
      const [nx, ny] = point(values[0], values[1]);
      if (upper === 'T') {
        const qx = previous === 'Q' || previous === 'T' ? 2 * x - controlX : x;
        const qy = previous === 'Q' || previous === 'T' ? 2 * y - controlY : y;
        segments.push({ type: 'C', x1: x + (qx - x) * 2 / 3, y1: y + (qy - y) * 2 / 3, x2: nx + (qx - nx) * 2 / 3, y2: ny + (qy - ny) * 2 / 3, x: nx, y: ny });
        controlX = qx; controlY = qy;
      } else if (upper === 'M') {
        segments.push({ type: 'M', x: nx, y: ny }); startX = nx; startY = ny;
      } else segments.push({ type: 'L', x: nx, y: ny });
      x = nx; y = ny;
      if (upper !== 'T') { controlX = x; controlY = y; }
      previous = upper;
      if (upper === 'M') command = relative ? 'l' : 'L';
    } else if (upper === 'H' || upper === 'V') {
      if (upper === 'H') x = relative ? x + values[0] : values[0];
      else y = relative ? y + values[0] : values[0];
      segments.push({ type: 'L', x, y }); controlX = x; controlY = y; previous = upper;
    } else if (upper === 'C' || upper === 'S') {
      let x1, y1, x2, y2, nx, ny;
      if (upper === 'C') {
        [x1, y1, x2, y2, nx, ny] = values;
        if (relative) { x1 += x; y1 += y; x2 += x; y2 += y; nx += x; ny += y; }
      } else {
        [x2, y2, nx, ny] = values;
        if (relative) { x2 += x; y2 += y; nx += x; ny += y; }
        x1 = previous === 'C' || previous === 'S' ? 2 * x - controlX : x;
        y1 = previous === 'C' || previous === 'S' ? 2 * y - controlY : y;
      }
      segments.push({ type: 'C', x1, y1, x2, y2, x: nx, y: ny });
      x = nx; y = ny; controlX = x2; controlY = y2; previous = upper;
    } else if (upper === 'Q') {
      let [qx, qy, nx, ny] = values;
      if (relative) { qx += x; qy += y; nx += x; ny += y; }
      segments.push({ type: 'C', x1: x + (qx - x) * 2 / 3, y1: y + (qy - y) * 2 / 3, x2: nx + (qx - nx) * 2 / 3, y2: ny + (qy - ny) * 2 / 3, x: nx, y: ny });
      x = nx; y = ny; controlX = qx; controlY = qy; previous = upper;
    } else if (upper === 'A') {
      const nx = relative ? x + values[5] : values[5], ny = relative ? y + values[6] : values[6];
      segments.push({ type: 'L', x: nx, y: ny }); x = nx; y = ny; controlX = x; controlY = y; previous = upper;
    }
  }
  return segments;
}

function visibleSvgPaths(svg) {
  return [...svgRoot(svg).querySelectorAll('path')]
    .filter((path) => Number(path.getAttribute('opacity') || 1) > 0)
    .map((path) => ({ d: path.getAttribute('d') || '', fill: path.getAttribute('fill') || '#000000' }));
}

function svgDimensions(svg) {
  return svgSize(svgRoot(svg));
}

function createEps(svg) {
  const { width, height } = svgDimensions(svg);
  const lines = [`%!PS-Adobe-3.0 EPSF-3.0`, `%%BoundingBox: 0 0 ${Math.ceil(width)} ${Math.ceil(height)}`, '1 setlinejoin 1 setlinecap'];
  for (const item of visibleSvgPaths(svg)) {
    const rgb = item.fill.match(/rgb\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*\)/i);
    const hex = item.fill.match(/^#([\da-f]{6})$/i)?.[1];
    const color = rgb ? rgb.slice(1).map(Number) : hex ? [0, 2, 4].map((i) => Number.parseInt(hex.slice(i, i + 2), 16)) : [0, 0, 0];
    lines.push(`${color[0] / 255} ${color[1] / 255} ${color[2] / 255} setrgbcolor`, 'newpath');
    for (const segment of parsePathData(item.d)) {
      if (segment.type === 'M') lines.push(`${segment.x} ${height - segment.y} moveto`);
      else if (segment.type === 'L') lines.push(`${segment.x} ${height - segment.y} lineto`);
      else if (segment.type === 'C') lines.push(`${segment.x1} ${height - segment.y1} ${segment.x2} ${height - segment.y2} ${segment.x} ${height - segment.y} curveto`);
      else if (segment.type === 'Z') lines.push('closepath');
    }
    lines.push('fill');
  }
  lines.push('showpage', '%%EOF');
  return new Blob([`${lines.join('\n')}\n`], { type: 'application/postscript' });
}

function createDxf(svg) {
  const { height } = svgDimensions(svg);
  const lines = ['0', 'SECTION', '2', 'HEADER', '9', '$INSUNITS', '70', '4', '0', 'ENDSEC', '0', 'SECTION', '2', 'ENTITIES'];
  const writePolyline = (points) => {
    if (points.length < 2) return;
    lines.push('0', 'LWPOLYLINE', '8', '0', '90', String(points.length), '70', '0');
    for (const [x, y] of points) lines.push('10', String(x), '20', String(height - y));
  };
  for (const item of visibleSvgPaths(svg)) {
    let points = [], current = [0, 0], start = [0, 0];
    const flush = () => { writePolyline(points); points = []; };
    for (const segment of parsePathData(item.d)) {
      if (segment.type === 'M') { flush(); current = [segment.x, segment.y]; start = current; points.push(current); }
      else if (segment.type === 'L') { current = [segment.x, segment.y]; points.push(current); }
      else if (segment.type === 'C') {
        const [x0, y0] = current;
        for (let step = 1; step <= 12; step += 1) {
          const t = step / 12, u = 1 - t;
          points.push([u ** 3 * x0 + 3 * u ** 2 * t * segment.x1 + 3 * u * t ** 2 * segment.x2 + t ** 3 * segment.x, u ** 3 * y0 + 3 * u ** 2 * t * segment.y1 + 3 * u * t ** 2 * segment.y2 + t ** 3 * segment.y]);
        }
        current = [segment.x, segment.y];
      } else if (segment.type === 'Z') { points.push(start); flush(); current = start; }
    }
    flush();
  }
  lines.push('0', 'ENDSEC', '0', 'EOF');
  return new Blob([`${lines.join('\n')}\n`], { type: 'application/dxf' });
}

async function exportImage(format) {
  const svg = $('downloads').dataset.svg;
  if (format === 'svg') return downloadBlob(new Blob([svg], { type: 'image/svg+xml' }), 'vectorized.svg');
  if (format === 'eps') return downloadBlob(createEps(svg), 'vectorized.eps');
  if (format === 'dxf') return downloadBlob(createDxf(svg), 'vectorized.dxf');
  if (format === 'svgz') {
    if (!('CompressionStream' in window)) throw new Error('SVGZ export is not supported by this browser.');
    const stream = new Blob([svg]).stream().pipeThrough(new CompressionStream('gzip'));
    return downloadBlob(await new Response(stream).blob(), 'vectorized.svgz');
  }
  if (format === 'zip') {
    const zip = new JSZip();
    zip.file('output.svg', svg);
    zip.file('preview.svg', svg);
    return downloadBlob(await zip.generateAsync({ type: 'blob', compression: 'DEFLATE' }), 'vector-result.zip');
  }
  if (format === 'pdf') {
    const root = svgRoot(svg), { width, height } = svgSize(root);
    const pdf = new window.jspdf.jsPDF({ orientation: width > height ? 'landscape' : 'portrait', unit: 'pt', format: [width, height], compress: true });
    await pdf.svg(root, { x: 0, y: 0, width, height });
    return downloadBlob(pdf.output('blob'), 'vectorized.pdf');
  }
  const canvas = await svgCanvas(svg, format === 'jpg', Number($('exportScale').value) || 1);
  if (format === 'tiff') return downloadBlob(tiffBlob(canvas.getContext('2d', { willReadFrequently: true }).getImageData(0, 0, canvas.width, canvas.height)), 'vectorized.tiff');
  const mime = { png: 'image/png', jpg: 'image/jpeg', webp: 'image/webp' }[format];
  if (!mime) throw new Error(`Unsupported export format: ${format}`);
  downloadBlob(await canvasBlob(canvas, mime, 0.95), `vectorized.${format}`);
}

const initialFile = $('file');
initialFile.addEventListener('change', (event) => choose(event.target.files[0]));
$('drop').addEventListener('dragover', (event) => { event.preventDefault(); $('drop').classList.add('over'); });
$('drop').addEventListener('dragleave', () => $('drop').classList.remove('over'));
$('drop').addEventListener('drop', (event) => { event.preventDefault(); $('drop').classList.remove('over'); choose(event.dataTransfer.files[0]); });
for (const id of ['colors', 'resolution', 'smooth', 'simplify', 'cleanup']) $(id).addEventListener('input', refreshControls);
document.querySelectorAll('[data-preset]').forEach((button) => button.addEventListener('click', () => {
  for (const [id, value] of Object.entries(presets[button.dataset.preset])) $(id).value = value;
  refreshControls(); button.classList.add('active');
}));
$('resetDefaults').addEventListener('click', () => {
  for (const [id, value] of Object.entries(defaults)) $(id).value = value;
  $('paletteMode').value = 'balanced'; $('removeBackground').checked = false; $('monochrome').checked = false;
  $('previewZoom').value = '1'; $('compareSlider').value = '50'; refreshControls();
  document.querySelector('[data-preset="balanced"]').classList.add('active'); setPreviewZoom('1'); updateCompare('50');
});
$('sample').addEventListener('click', loadRandomSample);
$('trace').addEventListener('click', traceImage);
$('compareSlider').addEventListener('input', (event) => updateCompare(event.target.value));
$('previewZoom').addEventListener('change', (event) => setPreviewZoom(event.target.value));
$('compare').addEventListener('pointermove', (event) => {
  if (panStart) return;
  if (event.pointerType === 'touch' || !$('afterImage').naturalWidth) return;
  const stage = $('compare').getBoundingClientRect(), x = event.clientX - stage.left, y = event.clientY - stage.top;
  const lens = $('lens'), lensWidth = lens.offsetWidth, lensHeight = lens.offsetHeight;
  lens.style.left = `${Math.max(0, Math.min(stage.width - lensWidth, x + 14))}px`;
  lens.style.top = `${Math.max(0, Math.min(stage.height - lensHeight, y + 14))}px`;
  const zoom = 3 * (Number($('previewZoom').value) || 1);
  const fit = Math.min(stage.width / $('afterImage').naturalWidth, stage.height / $('afterImage').naturalHeight);
  const scale = fit * zoom, iw = $('afterImage').naturalWidth * scale, ih = $('afterImage').naturalHeight * scale;
  lens.style.backgroundImage = `url("${previewUrl}")`; lens.style.backgroundSize = `${iw * 3}px ${ih * 3}px`;
  lens.style.backgroundPosition = `${lensWidth / 2 - (x - (stage.width - iw) / 2) * 3}px ${lensHeight / 2 - (y - (stage.height - ih) / 2) * 3}px`;
  lens.style.display = 'block';
});
$('compare').addEventListener('pointerleave', () => $('lens').style.display = 'none');
$('downloads').addEventListener('click', async (event) => {
  const button = event.target.closest('[data-format]');
  if (!button) return;
  try { await exportImage(button.dataset.format); setStatus(`${button.dataset.format.toUpperCase()} downloaded.`); }
  catch (error) { setStatus(error.message || 'Export failed. Try again with a smaller image.', true); }
});

$('clearHistory').addEventListener('click', () => {
  try { localStorage.removeItem('img2svg-history'); } catch {}
  renderHistory();
});

refreshControls();
renderHistory();
loadRandomSample();
if ('serviceWorker' in navigator) navigator.serviceWorker.register('./sw.js').catch(() => {});
