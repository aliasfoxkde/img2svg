const CACHE = 'img2svg-shell-v13';
const SHELL = ['./', './index.html', './app.js', './manifest.webmanifest', './icon.svg', './assets/app-BBzcQu3P.css', './fonts/pixelify-sans-latin.woff2', './samples/manifest.json', './vendor/potrace-wasm.js', './vendor/potrace-wasm-LICENSE.txt', './vendor/jszip.min.js', './vendor/jspdf.umd.min.js', './vendor/svg2pdf.umd.min.js', './vendor/tiff-decode/tiff_decode_wasm.js', './vendor/tiff-decode/tiff_decode_wasm_bg.wasm', './wasm-vips-engine.mjs', './trace-core.js', './trace-worker.js'];

// wasm-vips needs SharedArrayBuffer, which browsers only expose to
// cross-origin-isolated documents. GitHub Pages cannot send these headers, so
// the service worker adds them to navigation responses.
const ISOLATION_HEADERS = {
  'Cross-Origin-Opener-Policy': 'same-origin',
  'Cross-Origin-Embedder-Policy': 'require-corp',
};

function withIsolationHeaders(response) {
  if (!response || response.type === 'opaque' || response.status === 0) return response;
  const headers = new Headers(response.headers);
  for (const [name, value] of Object.entries(ISOLATION_HEADERS)) headers.set(name, value);
  return new Response(response.body, { status: response.status, statusText: response.statusText, headers });
}

self.addEventListener('install', (event) => {
  event.waitUntil((async () => {
    const cache = await caches.open(CACHE);
    await Promise.allSettled(SHELL.map((path) => cache.add(path)));
    const response = await cache.match('./samples/manifest.json');
    if (response) {
      const samples = await response.json();
      await Promise.allSettled(samples.map((sample) => cache.add(`./samples/${sample.file.split('/').map(encodeURIComponent).join('/')}`)));
    }
    await self.skipWaiting();
  })());
});

self.addEventListener('activate', (event) => {
  event.waitUntil((async () => {
    const keys = await caches.keys();
    await Promise.all(keys.filter((key) => key.startsWith('img2svg-shell-') && key !== CACHE).map((key) => caches.delete(key)));
    await self.clients.claim();
  })());
});

self.addEventListener('fetch', (event) => {
  if (event.request.method !== 'GET') return;
  const url = new URL(event.request.url);
  if (url.origin !== self.location.origin) return;
  event.respondWith((async () => {
    const cache = await caches.open(CACHE);
    if (url.origin === self.location.origin && url.pathname.endsWith('/samples/manifest.json')) {
      try {
        const fresh = await fetch(event.request);
        if (fresh.ok) await cache.put(event.request, fresh.clone());
        return fresh;
      } catch {
        return (await cache.match(event.request)) || Response.error();
      }
    }
    // Navigations go to the network first so a new deployment is picked up
    // immediately; the cached shell is only the offline fallback. Both carry
    // the isolation headers so the wasm-vips engine can use SharedArrayBuffer.
    if (event.request.mode === 'navigate') {
      try {
        const response = await fetch(event.request);
        if (response.ok) await cache.put(event.request, response.clone());
        return withIsolationHeaders(response);
      } catch {
        return withIsolationHeaders((await cache.match(event.request)) || (await cache.match('./index.html')) || Response.error());
      }
    }
    // Static assets: serve the cache immediately, refresh it in the background
    // so hashed wasm/js/css updates never get pinned behind a stale cache.
    const cached = await cache.match(event.request);
    const network = fetch(event.request)
      .then((response) => {
        if (response.ok || response.type === 'opaque') cache.put(event.request, response.clone());
        return response;
      })
      .catch(() => null);
    return cached || (await network) || Response.error();
  })());
});
