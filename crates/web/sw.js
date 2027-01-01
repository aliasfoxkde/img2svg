const CACHE_PREFIX = "img2svg-rust-pwa-";
const CACHE_NAME = `${CACHE_PREFIX}v3`;
const SHELL_FILES = [
  "./manifest.webmanifest",
  "./icon.svg",
  "./vendor/potrace-wasm.js",
  "./samples/manifest.json",
];

async function precacheShell(cache) {
  const scope = new URL(self.registration.scope);
  const indexUrl = new URL("./", scope);
  const requests = new Set([indexUrl.href]);
  for (const path of SHELL_FILES) requests.add(new URL(path, scope).href);

  try {
    const indexRequest = new Request(indexUrl, { cache: "reload" });
    const response = await fetch(indexRequest);
    if (response.ok) {
      await cache.put(indexRequest, response.clone());
      const html = await response.text();
      const references = [
        ...html.matchAll(/(?:src|href)=["']([^"']+)["']/g),
        ...html.matchAll(/["']([^"']+\.wasm)(?:\?[^"']*)?["']/g),
      ];
      for (const match of references) {
        try {
          const asset = new URL(match[1], indexUrl);
          if (asset.origin === scope.origin && asset.pathname.startsWith(scope.pathname)) {
            requests.add(asset.href);
          }
        } catch {
          // Ignore inline data URLs and malformed references.
        }
      }
    }
  } catch {
    // Keep the worker installable if the app shell is temporarily unavailable.
  }

  await Promise.all([...requests].map(async (url) => {
    try {
      const request = new Request(url, { cache: "reload" });
      const response = await fetch(new Request(request, { cache: "no-cache" }));
      if (response.ok) await cache.put(request, response);
    } catch {
      // Optional assets may be unavailable while the service worker installs.
    }
  }));
}

self.addEventListener("install", (event) => {
  event.waitUntil((async () => {
    const cache = await caches.open(CACHE_NAME);
    await precacheShell(cache);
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
      const response = await fetch(new Request(request, { cache: "no-cache" }));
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
