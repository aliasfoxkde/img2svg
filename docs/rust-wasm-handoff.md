# Browser tracing regression and Rust/WASM handoff

## Incident

On 2026-12-19, the local app became slower and produced worse traces after its root route was changed to serve `site/index.html`. That made `npm start` use the static browser converter instead of the known-good local dashboard. The browser converter uses ImageTracerJS; the local dashboard uses the `/api/vectorize` and `/api/convert` routes backed by Potrace and Sharp. The local API was still present, but the replacement frontend stopped calling it.

The regression was confirmed against the user-provided `backup.zip` in the main checkout: its `server.mjs` serves `local-dashboard.html` at `/`, `/dashboard`, `/dash.html`, and fallback routes. Its dashboard posts images to `/api/vectorize` and requests exports from `/api/convert`. The route was restored to that baseline. A POST of `samples/flat-color/spring-bird.svg` to the local API returned a job ID, and its SVG preview endpoint returned HTTP 200 with `image/svg+xml`.

The backup did not include the hosted `site/` PWA. Keep its static Pages deployment separate from the local dashboard until the Rust/WASM implementation reaches parity. Do not switch the local root route to `site/index.html` just to make the two current UIs look alike; that silently changes the tracing engine.

## Rust/WASM migration target

Replace the browser PWA's ImageTracerJS tracing engine with a Rust core compiled to WASM, while keeping conversion client-side. Do not add a paid service, server conversion dependency, or Web Worker. The goal is one browser UI and one tracing implementation at localhost, GitHub Pages, and Cloudflare Pages. Keep the restored Potrace/Sharp local dashboard available as the known-good comparison until the WASM build passes the checks below.

## Regression checks

- `npm start` at `/` serves the local dashboard, and a trace request reaches `/api/vectorize` until the WASM app has replaced that flow intentionally.
- The hosted PWA performs tracing and exports in the browser, sends no image data to a conversion API, and still works offline after its first successful load.
- `Wavy pattern · Black and white pattern` loads these defaults: 2 color layers, 500 px resolution, smoothing 1, tiny-detail removal 1, line cleanup 1, edge-background removal on, and Vivid palette mode.
- `Japanese temple` retains transparency around the background connected to image edges.
- `Spring bird · Flat color illustration` SVG decodes and traces in the browser.
- Compare WASM and the backed-up local engine on the same sample and settings. Record dimensions, trace time, output size, and visual differences; do not treat a page load or an export button as proof of parity.
- Preserve SVG, SVGZ, ZIP, PDF, PNG, JPG, WEBP, TIFF, EPS, and DXF exports. Raster scale options remain 1×, 2×, 4×, and 8×.
- Preserve browser-local history, including repeated filenames, date grouping, load, preview, download, info, and clear actions.
- Check old service-worker caches when changing the app shell; a local route change must not leave localhost showing a stale hosted shell.
