const $ = (id) => document.getElementById(id);
const defaults = { colors: 8, resolution: 900, smooth: 20, simplify: 2, cleanup: 0 };
const presets = {
  fast: { colors: 5, resolution: 600, smooth: 40, simplify: 5, cleanup: 0 },
  balanced: defaults,
  detailed: { colors: 18, resolution: 1400, smooth: 10, simplify: 1, cleanup: 1 }
};
let selectedFile = null;
let selectionVersion = 0;
let originalUrl = null;
let previewUrl = null;
let previousSampleId = null;
let sampleManifest = [];
let historyDbPromise = null;
let historyMigrationPromise = null;
let historyThumbUrls = [];
let activeTraceSvg = null;
let editorPalette = [];
let activeHistoryItem = null;
let historyEditTimer = null;

const ENGINE_OPTION_DEFAULTS = { kernel: 'lanczos3', quality: 95, png_compression: 6, svg_scale: 1 };
const ENGINE_OPTIONS_KEY = 'img2svg-engine-options-v1';
const ENGINE_KEY = 'img2svg-engine';
function loadEngineOptions() {
  let stored = {};
  try { stored = JSON.parse(localStorage.getItem(ENGINE_OPTIONS_KEY) || '{}') || {}; } catch { stored = {}; }
  return {
    canvas: { ...ENGINE_OPTION_DEFAULTS, ...(stored.canvas || {}) },
    'wasm-vips': { ...ENGINE_OPTION_DEFAULTS, ...(stored['wasm-vips'] || {}) },
  };
}
const engineOptions = loadEngineOptions();
const currentEngine = () => ($('engine').value === 'wasm-vips' ? 'wasm-vips' : 'canvas');
function saveEngineOptions() { try { localStorage.setItem(ENGINE_OPTIONS_KEY, JSON.stringify(engineOptions)); } catch {} }
function saveEngineChoice() { try { localStorage.setItem(ENGINE_KEY, currentEngine()); } catch {} }
function syncEngineOptionControls() {
  const name = currentEngine(); const options = engineOptions[name];
  $('engineOptionsFor').textContent = `for ${name}`;
  $('resizeKernel').value = options.kernel;
  $('rasterQuality').value = String(options.quality); $('rasterQualityValue').textContent = options.quality;
  $('pngCompression').value = String(options.png_compression); $('pngCompressionValue').textContent = options.png_compression;
  $('svgScale').value = String(options.svg_scale); $('svgScaleValue').textContent = options.svg_scale;
}
function readEngineOptionControls() {
  const options = engineOptions[currentEngine()];
  options.kernel = $('resizeKernel').value;
  options.quality = Number($('rasterQuality').value);
  options.png_compression = Number($('pngCompression').value);
  options.svg_scale = Number($('svgScale').value);
  saveEngineOptions(); syncEngineOptionControls();
}

let wasmEnginePromise = null;
async function ensureCrossOriginIsolation() {
  if (window.crossOriginIsolated) return true;
  if (!('serviceWorker' in navigator)) return false;
  try {
    await navigator.serviceWorker.register('./sw.js');
    await navigator.serviceWorker.ready;
  } catch { return false; }
  if (!sessionStorage.getItem('img2svg-isolation-reload')) {
    sessionStorage.setItem('img2svg-isolation-reload', '1');
    location.reload();
  }
  return false;
}
async function loadWasmEngine() {
  if (!(await ensureCrossOriginIsolation())) throw new Error('wasm-vips needs a cross-origin isolated page. Reload after the service worker installs, then try again.');
  wasmEnginePromise ??= (async () => {
    const [{ default: Vips }, { createWasmVipsEngine }] = await Promise.all([
      import('./vendor/wasm-vips/vips-es6.js'),
      import('./wasm-vips-engine.mjs'),
    ]);
    // resvg is a side module: libvips dlopen()s it for SVG load/export.
    return createWasmVipsEngine(() => Vips({ dynamicLibraries: ['vips-resvg.wasm'] }), { concurrency: Math.min(4, navigator.hardwareConcurrency || 4) });
  })();
  return wasmEnginePromise;
}

function expandToRgba(data, channels, width, height) {
  if (channels === 4) return new Uint8ClampedArray(data.buffer, data.byteOffset, data.byteLength);
  const pixels = width * height;
  const out = new Uint8ClampedArray(pixels * 4);
  for (let p = 0, i = 0; p < pixels; p += 1, i += channels) {
    if (channels === 2) { out[p * 4] = out[p * 4 + 1] = out[p * 4 + 2] = data[i]; out[p * 4 + 3] = data[i + 1]; }
    else if (channels === 3) { out[p * 4] = data[i]; out[p * 4 + 1] = data[i + 1]; out[p * 4 + 2] = data[i + 2]; out[p * 4 + 3] = 255; }
    else { out[p * 4] = out[p * 4 + 1] = out[p * 4 + 2] = data[i]; out[p * 4 + 3] = 255; }
  }
  return out;
}

async function canvasImageData(file, resolution, cleanup) {
  const decoded = await decodeImageFile(file);
  try {
    const scale = Math.min(1, resolution / Math.max(decoded.width, decoded.height));
    const width = Math.max(1, Math.round(decoded.width * scale));
    const height = Math.max(1, Math.round(decoded.height * scale));
    const canvas = document.createElement('canvas');
    canvas.width = width; canvas.height = height;
    const context = canvas.getContext('2d', { willReadFrequently: true });
    if (cleanup > 0) context.filter = `blur(${Math.min(3, cleanup * 0.3) * scale}px)`;
    decoded.draw(context, width, height);
    context.filter = 'none';
    return context.getImageData(0, 0, width, height);
  } finally { decoded.close(); }
}

async function wasmImageData(file, cleanup) {
  const engine = await loadWasmEngine();
  const { data, info } = await engine.decodeToRaw(new Uint8Array(await file.arrayBuffer()), {
    blurSigma: cleanup > 0 ? Math.min(3, cleanup * 0.3) : 0,
    maxDimension: Number($('resolution').value),
    kernel: engineOptions['wasm-vips'].kernel,
  });
  return new ImageData(expandToRgba(data, info.channels, info.width, info.height), info.width, info.height);
}

async function decodeToImageData(file, cleanup) {
  return currentEngine() === 'wasm-vips' ? wasmImageData(file, cleanup) : canvasImageData(file, Number($('resolution').value), cleanup);
}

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
  selectionVersion += 1;
  clearTimeout(historyEditTimer);
  if (originalUrl) URL.revokeObjectURL(originalUrl);
  originalUrl = URL.createObjectURL(file);
  $('sourceName').textContent = `${file.name} · ${(file.size / 1024 / 1024).toFixed(2)} MB`;
  $('drop').innerHTML = `<span><img class="thumb" src="${originalUrl}" alt="Selected source image"><strong>${file.name.replace(/[&<>"']/g, '')}</strong><small>Click to choose a different image</small><input id="file" type="file" accept="image/*,.avif,.gif,.tif,.tiff"></span>`;
  $('file').addEventListener('change', (event) => choose(event.target.files[0]));
  $('trace').disabled = false;
  $('compareEngines').disabled = false;
  $('compareReport').hidden = true;
  $('downloads').classList.add('hidden');
  $('vectorControls').classList.add('hidden');
  activeTraceSvg = null;
  activeHistoryItem = null;
  setStatus('');
}

async function loadRandomSample() {
  const button = $('sample');
  button.disabled = true;
  setStatus('Loading a random sample…');
  const version = selectionVersion;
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
    // A file the user picked while this request was in flight wins.
    if (version !== selectionVersion) return;
    const filename = sample.file.split('/').pop();
    const type = response.headers.get('content-type') || blob.type || (filename.toLowerCase().endsWith('.svg') ? 'image/svg+xml' : 'image/jpeg');
    choose(new File([blob], filename, { type }));
    applySettings(sample.settings);
    $('sourceName').textContent = `${sample.name} · ${sample.category}`;
    setStatus(`${sample.description} Recommended settings loaded.`);
  } catch (error) { setStatus(error.message || 'Could not load a sample image.', true); }
  finally { button.disabled = false; }
}

let tiffDecoderPromise = null;
function loadTiffDecoder() {
  tiffDecoderPromise ??= import('./vendor/tiff-decode/tiff_decode_wasm.js').then(async (module) => {
    await module.default();
    return module.decode_tiff;
  });
  return tiffDecoderPromise;
}

async function decodeImageWithWasm(file) {
  const decodeTiff = await loadTiffDecoder();
  const bytes = new Uint8Array(await file.arrayBuffer());
  const decoded = decodeTiff(bytes);
  const width = decoded.width, height = decoded.height, data = decoded.data;
  decoded.free();
  if (!width || !height) throw new Error('The source image has invalid dimensions.');
  return {
    width,
    height,
    draw: (context, targetWidth, targetHeight) => {
      const source = document.createElement('canvas');
      source.width = width; source.height = height;
      source.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(data), width, height), 0, 0);
      context.drawImage(source, 0, 0, targetWidth, targetHeight);
    },
    close: () => {}
  };
}

async function decodeImageFile(file) {
  try {
    return await decodeImageWithBrowser(file);
  } catch (error) {
    // Browsers other than Safari cannot display TIFF in an <img>; decode it in wasm instead.
    if (!(file.type === 'image/tiff' || /\.tiff?$/i.test(file.name))) throw error;
    setStatus('Decoding TIFF with the built-in decoder…');
    return decodeImageWithWasm(file);
  }
}

async function decodeImageWithBrowser(file) {
  const url = URL.createObjectURL(file);
  const image = new Image();
  try {
    await new Promise((resolve, reject) => {
      const timeout = setTimeout(() => reject(new Error('Image decoding timed out. Try a smaller image or save it as PNG or JPEG.')), 15000);
      image.onload = () => { clearTimeout(timeout); resolve(); };
      image.onerror = () => { clearTimeout(timeout); reject(new Error('The source image could not be decoded. Try a PNG, JPEG, or WebP image.')); };
      image.src = url;
    });
    if (!image.naturalWidth || !image.naturalHeight) throw new Error('The source image has invalid dimensions.');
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

function openHistoryDatabase() {
  if (!('indexedDB' in window)) return Promise.reject(new Error('This browser does not support local history storage.'));
  if (!historyDbPromise) historyDbPromise = new Promise((resolve, reject) => {
    const request = indexedDB.open('img2svg-history', 1);
    request.onupgradeneeded = () => {
      if (!request.result.objectStoreNames.contains('traces')) request.result.createObjectStore('traces', { keyPath: 'id' });
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error || new Error('Could not open local history storage.'));
  });
  return historyDbPromise;
}

function transactionComplete(transaction) {
  return new Promise((resolve, reject) => {
    transaction.oncomplete = resolve;
    transaction.onerror = () => reject(transaction.error || new Error('History storage failed.'));
    transaction.onabort = () => reject(transaction.error || new Error('History storage was interrupted.'));
  });
}

async function historyDatabase() {
  const database = await openHistoryDatabase();
  if (!historyMigrationPromise) historyMigrationPromise = (async () => {
    let legacy = [];
    try { legacy = JSON.parse(localStorage.getItem('img2svg-history') || '[]'); } catch {}
    if (!Array.isArray(legacy) || !legacy.length) return;
    const transaction = database.transaction('traces', 'readwrite');
    const done = transactionComplete(transaction);
    for (const [index, item] of legacy.entries()) {
      if (typeof item.svg !== 'string') continue;
      transaction.objectStore('traces').put({ id: item.id || `legacy-${item.created || Date.now()}-${index}`, name: item.name || 'Image', created: Number(item.created) || Date.now(), svg: item.svg });
    }
    await done;
    try { localStorage.removeItem('img2svg-history'); } catch {}
  })();
  await historyMigrationPromise;
  return database;
}

async function readHistory() {
  const database = await historyDatabase();
  return new Promise((resolve, reject) => {
    const request = database.transaction('traces', 'readonly').objectStore('traces').getAll();
    request.onsuccess = () => resolve(request.result.sort((a, b) => b.created - a.created || b.id.localeCompare(a.id)));
    request.onerror = () => reject(request.error || new Error('Could not read saved history.'));
  });
}

async function saveToHistory(svg) {
  const item = { id: crypto.randomUUID?.() || `trace-${Date.now()}-${Math.random().toString(36).slice(2)}`, name: selectedFile?.name || 'Image', created: Date.now(), svg };
  try {
    const database = await historyDatabase();
    const transaction = database.transaction('traces', 'readwrite');
    const done = transactionComplete(transaction);
    transaction.objectStore('traces').put(item);
    await done;
    await renderHistory();
    return item;
  } catch (error) {
    setStatus(`Trace complete, but local history could not save this result: ${error.message}`, true);
    return null;
  }
}

function dateGroupKey(date) {
  return `${date.getFullYear()}-${date.getMonth()}-${date.getDate()}`;
}

function dateGroupLabel(date) {
  const now = new Date(), yesterday = new Date();
  yesterday.setDate(now.getDate() - 1);
  if (dateGroupKey(date) === dateGroupKey(now)) return 'Today';
  if (dateGroupKey(date) === dateGroupKey(yesterday)) return 'Yesterday';
  return date.toLocaleDateString(undefined, { dateStyle: 'full' });
}

function openHistoryPreview(item) {
  const url = URL.createObjectURL(new Blob([item.svg], { type: 'image/svg+xml' }));
  window.open(url, '_blank', 'noopener,noreferrer');
  setTimeout(() => URL.revokeObjectURL(url), 60000);
}

function showHistoryInfo(item) {
  const { width, height } = svgSize(svgRoot(item.svg));
  $('historyInfoTitle').textContent = item.name;
  const list = $('historyInfoList');
  list.replaceChildren();
  for (const [label, value] of [
    ['Created', new Date(item.created).toLocaleString()],
    ['Dimensions', `${Math.round(width)} × ${Math.round(height)} px`],
    ['SVG size', `${(new Blob([item.svg]).size / 1024).toFixed(1)} KB`]
  ]) {
    const term = document.createElement('dt'), description = document.createElement('dd');
    term.textContent = label; description.textContent = value; list.append(term, description);
  }
  $('historyInfoDialog').showModal();
}

function loadHistoryItem(item) {
  clearTimeout(historyEditTimer);
  if (previewUrl) URL.revokeObjectURL(previewUrl);
  previewUrl = null;
  activeHistoryItem = item;
  $('trace').disabled = true;
  displayVector(item.svg, true);
  selectPreviewTab('preview');
  setStatus(`Loaded ${item.name} from device history.`);
}

async function renderHistory() {
  const list = $('historyList');
  if (!list) return;
  list.replaceChildren();
  historyThumbUrls.forEach(URL.revokeObjectURL);
  historyThumbUrls = [];
  try {
    const items = await readHistory();
    $('historyCount').textContent = String(items.length);
    $('historyPanelCount').textContent = `${items.length} item${items.length === 1 ? '' : 's'}`;
    if (!items.length) { list.innerHTML = '<span class="history-empty">No saved traces yet</span>'; return; }
    let currentDay = null, dayList = null;
    for (const item of items) {
      const date = new Date(item.created), key = dateGroupKey(date);
      if (key !== currentDay) {
        currentDay = key;
        const group = document.createElement('section'); group.className = 'history-day';
        const heading = document.createElement('h3'); heading.className = 'history-date'; heading.textContent = dateGroupLabel(date);
        dayList = document.createElement('div'); dayList.className = 'history-day-list';
        group.append(heading, dayList); list.append(group);
      }
      const entry = document.createElement('article'); entry.className = 'history-entry';
      const thumb = document.createElement('img'); thumb.className = 'history-thumb'; thumb.alt = ''; thumb.loading = 'lazy';
      thumb.src = URL.createObjectURL(new Blob([item.svg], { type: 'image/svg+xml' })); historyThumbUrls.push(thumb.src);
      const details = document.createElement('div'); details.className = 'history-details';
      const title = document.createElement('span'); title.className = 'history-title'; title.textContent = item.name;
      const time = document.createElement('div'); time.className = 'history-time'; time.textContent = date.toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' });
      details.append(title, time);
      const actions = document.createElement('div'); actions.className = 'history-actions';
      const addAction = (label, action) => { const button = document.createElement('button'); button.type = 'button'; button.className = 'btn history-action'; button.textContent = label; button.addEventListener('click', action); actions.append(button); };
      addAction('Load', () => loadHistoryItem(item));
      addAction('Preview', () => openHistoryPreview(item));
      addAction('Download', () => downloadBlob(new Blob([item.svg], { type: 'image/svg+xml' }), `vectorized-${item.name.replace(/\.[^.]+$/, '').replace(/[^a-z0-9_-]+/gi, '-')}.svg`));
      addAction('Info', () => showHistoryInfo(item));
      entry.append(thumb, details, actions); dayList.append(entry);
    }
  } catch (error) {
    $('historyCount').textContent = '0'; $('historyPanelCount').textContent = 'Unavailable';
    const message = document.createElement('span'); message.className = 'history-error'; message.textContent = `History could not be loaded: ${error.message}`; list.append(message);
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

let traceWorker = null;
let traceWorkerJobs = new Map();
let traceJobId = 0;

function getTraceWorker() {
  if (traceWorker) return traceWorker;
  try {
    traceWorker = new Worker('./trace-worker.js', { type: 'module' });
  } catch {
    traceWorker = false;
    return null;
  }
  traceWorker.onmessage = (event) => {
    const job = traceWorkerJobs.get(event.data.id);
    if (!job) return;
    if (event.data.type === 'progress') job.onProgress(event.data.layer, event.data.total);
    else {
      traceWorkerJobs.delete(event.data.id);
      if (event.data.type === 'done') job.resolve(event.data.svg);
      else job.reject(new Error(event.data.message || 'Tracing failed in the worker.'));
    }
  };
  traceWorker.onerror = (event) => {
    for (const job of traceWorkerJobs.values()) job.reject(new Error(event.message || 'The tracing worker failed to load.'));
    traceWorkerJobs.clear();
    traceWorker = false;
  };
  return traceWorker;
}

async function traceInWorker(imageData, settings, onProgress) {
  const worker = getTraceWorker();
  if (!worker) {
    const { traceLikeBackup } = await import('./trace-core.js');
    return traceLikeBackup(imageData, settings, onProgress);
  }
  const id = ++traceJobId;
  // Hand the pixel buffer to the worker instead of copying it.
  const buffer = imageData.data.buffer;
  return new Promise((resolve, reject) => {
    traceWorkerJobs.set(id, { resolve, reject, onProgress });
    worker.postMessage({ id, width: imageData.width, height: imageData.height, buffer, settings }, [buffer]);
  });
}

async function traceImage() {
  if (!selectedFile) return;
  $('trace').disabled = true;
  $('downloads').classList.add('hidden');
  setStatus('Tracing in your browser…');
  try {
    const imageData = await decodeToImageData(selectedFile, Number($('cleanup').value));
    const svg = await traceInWorker(imageData, {
      colors: Number($('colors').value),
      simplify: Number($('simplify').value),
      smoothing: Number($('smooth').value),
      paletteMode: $('paletteMode').value,
      removeBackground: $('removeBackground').checked,
      monochrome: $('monochrome').checked
    }, (layer, total) => setStatus(`Tracing color layer ${layer} of ${total}…`));
    if (previewUrl) URL.revokeObjectURL(previewUrl);
    previewUrl = null;
    $('trace').disabled = false;
    displayVector(svg);
    selectPreviewTab('preview');
    const savedHistoryItem = await saveToHistory(svg);
    activeHistoryItem = savedHistoryItem;
    $('trace').disabled = false;
    if (savedHistoryItem) setStatus('Trace complete. Choose an export format to download.');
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

function selectPreviewTab(tab) {
  const preview = tab === 'preview';
  $('previewTab').classList.toggle('active', preview);
  $('historyTab').classList.toggle('active', !preview);
  $('previewTab').setAttribute('aria-selected', String(preview));
  $('historyTab').setAttribute('aria-selected', String(!preview));
  $('previewPane').classList.toggle('hidden', !preview);
  $('historyPane').classList.toggle('hidden', preview);
}

function colorToHex(color) {
  const value = String(color || '').trim().toLowerCase();
  const hex = value.match(/^#([\da-f]{3}|[\da-f]{6})$/i)?.[1];
  if (hex) {
    const expanded = hex.length === 3 ? [...hex].map((digit) => digit + digit).join('') : hex;
    return `#${expanded}`;
  }
  const rgb = value.match(/^rgba?\(\s*([\d.]+)(%)?\s*[, ]\s*([\d.]+)(%)?\s*[, ]\s*([\d.]+)(%)?(?:\s*[,/]\s*[\d.]+%?)?\s*\)$/i);
  if (!rgb) return ({ black: '#000000', white: '#ffffff', red: '#ff0000', green: '#008000', blue: '#0000ff', yellow: '#ffff00', cyan: '#00ffff', magenta: '#ff00ff', gray: '#808080', grey: '#808080', orange: '#ffa500', purple: '#800080' })[value] || null;
  const channels = [1, 3, 5].map((index) => {
    const scaled = Number(rgb[index]) * (rgb[index + 1] ? 2.55 : 1);
    return Math.round(Math.max(0, Math.min(255, scaled)));
  });
  return `#${channels.map((channel) => channel.toString(16).padStart(2, '0')).join('')}`;
}

function rgbToHsl([red, green, blue]) {
  red /= 255; green /= 255; blue /= 255;
  const max = Math.max(red, green, blue), min = Math.min(red, green, blue), delta = max - min;
  let hue = 0, saturation = 0;
  const lightness = (max + min) / 2;
  if (delta) {
    saturation = delta / (1 - Math.abs(2 * lightness - 1));
    if (max === red) hue = ((green - blue) / delta) % 6;
    else if (max === green) hue = (blue - red) / delta + 2;
    else hue = (red - green) / delta + 4;
    hue *= 60;
  }
  return [((hue + 360) % 360) / 360, saturation, lightness];
}

function hslToRgb([hue, saturation, lightness]) {
  const chroma = (1 - Math.abs(2 * lightness - 1)) * saturation;
  const section = hue * 6;
  const x = chroma * (1 - Math.abs(section % 2 - 1));
  const match = lightness - chroma / 2;
  const rgb = section < 1 ? [chroma, x, 0] : section < 2 ? [x, chroma, 0] : section < 3 ? [0, chroma, x] : section < 4 ? [0, x, chroma] : section < 5 ? [x, 0, chroma] : [chroma, 0, x];
  return rgb.map((value) => Math.round((value + match) * 255));
}

function editedColor(hex) {
  let channels = hex.match(/[\da-f]{2}/gi).slice(0, 3).map((value) => Number.parseInt(value, 16));
  const brightness = Number($('brightness').value) / 100;
  const contrast = Number($('contrast').value) - 100;
  const factor = (259 * (contrast + 255)) / (255 * (259 - contrast));
  channels = channels.map((value) => Math.max(0, Math.min(255, ((value * brightness - 128) * factor) + 128)));
  let [hue, saturation, lightness] = rgbToHsl(channels);
  hue = (hue + Number($('hue').value) / 360 + 1) % 1;
  saturation = Math.max(0, Math.min(1, saturation * Number($('saturation').value) / 100));
  channels = hslToRgb([hue, saturation, lightness]);
  return `#${channels.map((value) => value.toString(16).padStart(2, '0')).join('')}`;
}

function renderPaletteControls(svg) {
  const root = svgRoot(svg), colors = [...new Set([...root.querySelectorAll('[fill]')].map((node) => colorToHex(node.getAttribute('fill'))).filter(Boolean))];
  editorPalette = colors.map((color) => ({ original: color, color, visible: true }));
  const container = $('paletteControls');
  container.replaceChildren();
  if (!editorPalette.length) {
    const empty = document.createElement('span'); empty.className = 'history-empty'; empty.textContent = 'No editable color layers found.'; container.append(empty); return;
  }
  editorPalette.forEach((layer, index) => {
    const row = document.createElement('div'); row.className = 'palette-row';
    const visible = document.createElement('input'); visible.type = 'checkbox'; visible.checked = true; visible.setAttribute('aria-label', `Show color layer ${layer.original}`);
    const picker = document.createElement('input'); picker.type = 'color'; picker.value = layer.color; picker.setAttribute('aria-label', `Replace ${layer.original}`);
    const label = document.createElement('span'); label.className = 'palette-label'; label.textContent = layer.original;
    visible.addEventListener('input', () => { editorPalette[index].visible = visible.checked; updateVectorOutput(); });
    picker.addEventListener('input', () => { editorPalette[index].color = picker.value; updateVectorOutput(); });
    row.append(visible, picker, label); container.append(row);
  });
}

function applyVectorEdits(svg) {
  const root = svgRoot(svg);
  for (const shape of root.querySelectorAll('[fill]')) {
    const original = colorToHex(shape.getAttribute('fill'));
    const layer = editorPalette.find((item) => item.original === original);
    if (!layer) continue;
    if (!layer.visible) shape.style.display = 'none';
    else {
      shape.style.removeProperty('display');
      shape.setAttribute('fill', editedColor(layer.color));
    }
  }
  return new XMLSerializer().serializeToString(root);
}

function updateVectorOutput() {
  if (!activeTraceSvg) return;
  for (const [id, suffix] of [['brightness', '%'], ['contrast', '%'], ['saturation', '%'], ['hue', '°']]) $(id + 'Value').textContent = `${$(id).value}${suffix}`;
  const svg = applyVectorEdits(activeTraceSvg);
  if (previewUrl) URL.revokeObjectURL(previewUrl);
  previewUrl = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
  $('afterImage').src = previewUrl;
  $('downloads').dataset.svg = svg;
  $('previewSvg').href = previewUrl;
  if (activeHistoryItem) {
    const historyRecord = activeHistoryItem;
    clearTimeout(historyEditTimer);
    historyEditTimer = setTimeout(async () => {
      try {
        const database = await historyDatabase();
        const transaction = database.transaction('traces', 'readwrite');
        const done = transactionComplete(transaction);
        const updatedRecord = { ...historyRecord, svg };
        transaction.objectStore('traces').put(updatedRecord);
        await done;
        if (activeHistoryItem?.id === updatedRecord.id) activeHistoryItem = updatedRecord;
      } catch {}
    }, 300);
  }
}

function displayVector(svg, history = false) {
  activeTraceSvg = svg;
  for (const [id, value] of Object.entries({ brightness: 100, contrast: 100, saturation: 100, hue: 0 })) $(id).value = value;
  renderPaletteControls(svg);
  $('vectorControls').classList.remove('hidden');
  $('compare').classList.toggle('history-view', history);
  $('beforeImage').src = history ? 'data:image/gif;base64,R0lGODlhAQABAAD/ACwAAAAAAQABAAACADs=' : originalUrl;
  $('empty').classList.add('hidden'); $('compare').classList.remove('hidden'); $('downloads').classList.remove('hidden');
  updateVectorOutput();
  const resizeCompare = () => $('beforeImage').style.width = `${$('compare').clientWidth}px`;
  resizeCompare();
  window.compareResizeObserver?.disconnect();
  window.compareResizeObserver = new ResizeObserver(resizeCompare);
  window.compareResizeObserver.observe($('compare'));
  updateCompare($('compareSlider').value);
  setPreviewZoom($('previewZoom').value);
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
    .filter((path) => Number(path.getAttribute('opacity') ?? 1) * Number(path.getAttribute('fill-opacity') ?? 1) > 0 && path.style.display !== 'none' && !path.closest('[display="none"]'))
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
  const scale = Number($('exportScale').value) || 1;
  if (currentEngine() === 'wasm-vips' && ['png', 'jpg', 'webp', 'tiff'].includes(format)) {
    const engine = await loadWasmEngine();
    const options = engineOptions['wasm-vips'];
    const root = svgRoot(svg), { width, height } = svgSize(root);
    const renderScale = Math.min(8, scale * options.svg_scale);
    if (width * height * renderScale * renderScale > 64000000) throw new Error('That scale would exceed the 64 megapixel export limit. Choose a smaller scale or lower trace resolution.');
    const bytes = await engine.svgToRaster(new TextEncoder().encode(svg), format, { quality: options.quality, svgScale: renderScale, pngCompression: options.png_compression });
    const mime = { png: 'image/png', jpg: 'image/jpeg', webp: 'image/webp', tiff: 'image/tiff' }[format];
    return downloadBlob(new Blob([bytes], { type: mime }), `vectorized.${format}`);
  }
  const canvas = await svgCanvas(svg, format === 'jpg', scale);
  if (format === 'tiff') return downloadBlob(tiffBlob(canvas.getContext('2d', { willReadFrequently: true }).getImageData(0, 0, canvas.width, canvas.height)), 'vectorized.tiff');
  const mime = { png: 'image/png', jpg: 'image/jpeg', webp: 'image/webp' }[format];
  if (!mime) throw new Error(`Unsupported export format: ${format}`);
  downloadBlob(await canvasBlob(canvas, mime, 0.95), `vectorized.${format}`);
}

function imageDiff(a, b) {
  if (a.width !== b.width || a.height !== b.height) return { sameDimensions: false, canvas: [a.width, a.height], wasmVips: [b.width, b.height] };
  let rgbTotal = 0, alphaTotal = 0, max = 0, changed = 0, significant = 0;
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
    max = Math.max(max, pixelDelta);
    if (pixelDelta > 0) changed += 1;
    if (pixelDelta > 8) significant += 1;
  }
  const pixels = a.width * a.height;
  return { sameDimensions: true, width: a.width, height: a.height, rgb: rgbTotal / (pixels * 3), alpha: alphaTotal / pixels, max, changed: changed / pixels, significant: significant / pixels };
}

async function compareEngines() {
  if (!selectedFile) return;
  const button = $('compareEngines'), report = $('compareReport');
  button.disabled = true; report.hidden = false; report.textContent = 'Comparing engines…';
  try {
    const resolution = Number($('resolution').value), cleanup = Number($('cleanup').value);
    const canvasStart = performance.now();
    const canvas = await canvasImageData(selectedFile, resolution, cleanup);
    const canvasMs = Math.round(performance.now() - canvasStart);
    const wasmStart = performance.now();
    const wasm = await wasmImageData(selectedFile, cleanup);
    const wasmMs = Math.round(performance.now() - wasmStart);
    const diff = imageDiff(canvas, wasm);
    const lines = [`canvas: ${canvas.width}×${canvas.height} · ${canvasMs} ms`, `wasm-vips: ${wasm.width}×${wasm.height} · ${wasmMs} ms`];
    if (diff.sameDimensions) lines.push(`diff: ${(diff.changed * 100).toFixed(2)}% pixels differ (${(diff.significant * 100).toFixed(2)}% by >8) · rgb ${diff.rgb.toFixed(2)} · alpha ${diff.alpha.toFixed(2)} · max ${diff.max}`);
    else lines.push(`diff: dimensions differ · canvas ${diff.canvas.join('×')} · wasm-vips ${diff.wasmVips.join('×')}`);
    report.textContent = lines.join('\n');
    setStatus('Comparison complete.');
  } catch (error) {
    report.textContent = error.message || String(error);
    setStatus(error.message || 'Comparison failed.', true);
  } finally { button.disabled = false; }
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
  $('engine').value = 'canvas'; engineOptions.canvas = { ...ENGINE_OPTION_DEFAULTS }; saveEngineOptions(); saveEngineChoice(); syncEngineOptionControls();
  $('paletteMode').value = 'balanced'; $('removeBackground').checked = false; $('monochrome').checked = false;
  $('previewZoom').value = '1'; $('compareSlider').value = '50'; refreshControls();
  document.querySelector('[data-preset="balanced"]').classList.add('active'); setPreviewZoom('1'); updateCompare('50');
});
$('sample').addEventListener('click', loadRandomSample);
$('trace').addEventListener('click', traceImage);
$('compareEngines').addEventListener('click', compareEngines);
$('engine').addEventListener('change', async () => {
  saveEngineChoice(); syncEngineOptionControls();
  if (currentEngine() === 'wasm-vips' && !window.crossOriginIsolated) {
    setStatus('Enabling the WebAssembly engine…');
    await ensureCrossOriginIsolation();
  }
});
$('resizeKernel').addEventListener('change', readEngineOptionControls);
for (const id of ['rasterQuality', 'pngCompression', 'svgScale']) $(id).addEventListener('input', readEngineOptionControls);
$('resetEngineOptions').addEventListener('click', () => { engineOptions[currentEngine()] = { ...ENGINE_OPTION_DEFAULTS }; saveEngineOptions(); syncEngineOptionControls(); });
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

$('previewTab').addEventListener('click', () => selectPreviewTab('preview'));
$('historyTab').addEventListener('click', () => { selectPreviewTab('history'); renderHistory(); });
for (const id of ['brightness', 'contrast', 'saturation', 'hue']) $(id).addEventListener('input', updateVectorOutput);
$('resetVectorEdits').addEventListener('click', () => {
  for (const [id, value] of Object.entries({ brightness: 100, contrast: 100, saturation: 100, hue: 0 })) $(id).value = value;
  if (activeTraceSvg) renderPaletteControls(activeTraceSvg);
  updateVectorOutput();
});
$('clearHistory').addEventListener('click', async () => {
  try {
    const database = await historyDatabase();
    const transaction = database.transaction('traces', 'readwrite');
    const done = transactionComplete(transaction);
    transaction.objectStore('traces').clear();
    await done;
    clearTimeout(historyEditTimer);
    activeHistoryItem = null;
    try { localStorage.removeItem('img2svg-history'); } catch {}
    await renderHistory();
  } catch (error) {
    $('historyList').replaceChildren(Object.assign(document.createElement('span'), { className: 'history-error', textContent: `Could not clear history: ${error.message}` }));
  }
});
$('historyInfoDialog').addEventListener('click', (event) => { if (event.target === $('historyInfoDialog')) $('historyInfoDialog').close(); });

try { if (localStorage.getItem(ENGINE_KEY) === 'wasm-vips') $('engine').value = 'wasm-vips'; } catch {}
syncEngineOptionControls();
if (currentEngine() === 'wasm-vips' && !window.crossOriginIsolated) ensureCrossOriginIsolation();
refreshControls();
renderHistory();
loadRandomSample();
if ('serviceWorker' in navigator) navigator.serviceWorker.register('./sw.js').catch(() => {});
