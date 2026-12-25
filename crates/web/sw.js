const CACHE_PREFIX = "img2svg-rust-pwa-";
const CACHE_NAME = `${CACHE_PREFIX}v1`;
const SHELL_FILES = [
  "./",
  "./manifest.webmanifest",
  "./icon.svg",
  "./styles.css",
  "./img2svg-web.js",
  "./img2svg-web_bg.wasm",
  "./vendor/potrace-wasm.js",
  "./samples/manifest.json",
];

self.addEventListener("install", (event) => {
  event.waitUntil((async () => {
    const cache = await caches.open(CACHE_NAME);
    await Promise.all(SHELL_FILES.map(async (path) => {
      const request = new Request(new URL(path, self.registration.scope), { cache: "reload" });
      try {
        const response = await fetch(request);
        if (response.ok) await cache.put(request, response);
      } catch {
        // Keep the worker installable when an optional asset is temporarily unavailable.
      }
    }));
    await self.skipWaiting();
  })());
});

self.addEventListener("activate", (event) => {
  event.waitUntil((async () => {
    const keys = await caches.keys();
    await Promise.all(keys
      .filter((key) => key.startsWith(CACHE_PREFIX) && key !== CACHE_NAME)
      .map((key) => caches.delete(key)));
    await self.clients.claim();
  })());
});

self.addEventListener("fetch", (event) => {
  const request = event.request;
  const url = new URL(request.url);
  const scope = new URL(self.registration.scope);
  if (request.method !== "GET" || url.origin !== scope.origin || !url.pathname.startsWith(scope.pathname)) {
    return;
  }

  event.respondWith((async () => {
    const cache = await caches.open(CACHE_NAME);
    try {
      const response = await fetch(request);
      if (response.ok) {
        try {
          await cache.put(request, response.clone());
        } catch {
          // Quota limits must not prevent the online response from reaching the app.
        }
      }
      return response;
    } catch {
      const cached = await cache.match(request);
      if (cached) return cached;
      if (request.mode === "navigate") {
        return (await cache.match(new URL("./", scope))) || Response.error();
      }
      return Response.error();
    }
  })());
});
