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
  if (!file.type.startsWith('image/')) return setStatus('Choose a supported image file.', true);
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
    choose(new File([await response.blob()], sample.file.split('/').pop(), { type: response.headers.get('content-type') || 'image/svg+xml' }));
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
}

function buildPalette(size, monochrome) {
  if (monochrome) return Array.from({ length: size }, (_, index) => {
    const shade = Math.round((index / (size - 1)) * 255);
    return { r: shade, g: shade, b: shade, a: 255 };
  });
  return undefined;
}

function updateCompare(value) {
  $('beforeClip').style.width = `${value}%`;
  $('compareLine').style.left = `${value}%`;
}

function setPreviewZoom(value) {
  const zoom = Number(value) || 1;
  $('compare').style.setProperty('--zoom', zoom);
  $('compare').classList.toggle('zoomed', zoom > 1);
}

async function traceImage() {
  if (!selectedFile) return;
  $('trace').disabled = true;
  $('downloads').classList.add('hidden');
  setStatus('Tracing in your browser…');
  try {
    const bitmap = await createImageBitmap(selectedFile);
    const scale = Math.min(1, Number($('resolution').value) / Math.max(bitmap.width, bitmap.height));
    const width = Math.max(1, Math.round(bitmap.width * scale));
    const height = Math.max(1, Math.round(bitmap.height * scale));
    const canvas = document.createElement('canvas');
    canvas.width = width; canvas.height = height;
    const context = canvas.getContext('2d', { willReadFrequently: true });
    context.drawImage(bitmap, 0, 0, width, height);
    bitmap.close();
    const imageData = context.getImageData(0, 0, width, height);
    if ($('monochrome').checked) {
      for (let i = 0; i < imageData.data.length; i += 4) {
        const gray = Math.round(imageData.data[i] * 0.299 + imageData.data[i + 1] * 0.587 + imageData.data[i + 2] * 0.114);
        imageData.data[i] = imageData.data[i + 1] = imageData.data[i + 2] = gray;
      }
    }
    if ($('removeBackground').checked) removeEdgeBackground(imageData);
    const smooth = Number($('smooth').value);
    const svg = ImageTracer.imagedataToSVG(imageData, {
      numberofcolors: Number($('colors').value),
      colorsampling: $('paletteMode').value === 'vivid' ? 1 : 2,
      colorquantcycles: 3,
      pal: buildPalette(Number($('colors').value), $('monochrome').checked),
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
    setStatus('Trace complete. Choose SVG, PNG, or JPG to download.');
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

async function exportImage(format) {
  const svg = $('downloads').dataset.svg;
  if (format === 'svg') return downloadBlob(new Blob([svg], { type: 'image/svg+xml' }), 'vectorized.svg');
  const image = new Image();
  image.src = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
  await image.decode();
  const canvas = document.createElement('canvas');
  canvas.width = image.naturalWidth; canvas.height = image.naturalHeight;
  const context = canvas.getContext('2d');
  if (format === 'jpg') { context.fillStyle = '#fff'; context.fillRect(0, 0, canvas.width, canvas.height); }
  context.drawImage(image, 0, 0);
  canvas.toBlob((blob) => blob && downloadBlob(blob, `vectorized.${format}`), format === 'jpg' ? 'image/jpeg' : 'image/png', 0.95);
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
  catch { setStatus('Export failed. Try again with a smaller image.', true); }
});

refreshControls();
loadRandomSample();
if ('serviceWorker' in navigator) navigator.serviceWorker.register('./sw.js').catch(() => {});
