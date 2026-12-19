const CACHE = 'img2svg-shell-v9';
const SHELL = ['./', './index.html', './app.js', './manifest.webmanifest', './icon.svg', './assets/app-BBzcQu3P.css', './fonts/pixelify-sans-latin.woff2', './samples/manifest.json', './vendor/potrace-wasm.js', './vendor/potrace-wasm-LICENSE.txt', './vendor/jszip.min.js', './vendor/jspdf.umd.min.js', './vendor/svg2pdf.umd.min.js'];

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
    const cached = await cache.match(event.request);
    if (cached) return cached;
    try {
      const response = await fetch(event.request);
      if (response.ok || response.type === 'opaque') cache.put(event.request, response.clone());
      return response;
    } catch {
      return cached || Response.error();
    }
  })());
});
