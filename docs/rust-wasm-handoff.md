# Browser tracing regression and Rust/WASM handoff

## Incident

On 2026-12-19, the local app became slower and produced worse traces after its root route was changed to serve `site/index.html`. That made `npm start` use the static browser converter instead of the known-good local dashboard. The browser converter uses ImageTracerJS; the local dashboard uses the `/api/vectorize` and `/api/convert` routes backed by Potrace and Sharp. The local API was still present, but the replacement frontend stopped calling it.

The regression was confirmed against the user-provided `backup.zip` in the main checkout: its `server.mjs` serves `local-dashboard.html` at `/`, `/dashboard`, `/dash.html`, and fallback routes. Its dashboard posts images to `/api/vectorize` and requests exports from `/api/convert`. The route was restored to that baseline. A POST of `samples/flat-color/spring-bird.svg` to the local API returned a job ID, and its SVG preview endpoint returned HTTP 200 with `image/svg+xml`.

The backup did not include the hosted `site/` PWA. Keep its static Pages deployment separate from the local dashboard until its client-side engine is verified against the backed-up converter. Do not switch the local root route to `site/index.html` just to make the two current UIs look alike; that silently changes the tracing engine.

## Conversion mismatch confirmed on 2026-12-19

The History tab and export controls are not evidence of conversion parity. The hosted app previously used ImageTracerJS, while the backup uses `buildColorSvg` in `server.mjs`: Sharp applies EXIF rotation, optional grayscale, cleanup blur and downsize-only resolution; pixels are quantized to a 5-bit RGB histogram palette; background removal chooses the most common palette color sampled along the border; each palette color is traced as a separate binary mask with Potrace; Potrace receives `turdSize=max(1,simplify)` and `optTolerance=clamp(smoothing/100, 0.05, 1)`; transparent SVG layers are combined at the original post-resize dimensions. The current Pages source has been changed to use Potrace WASM with the same palette, border-layer, and per-color-mask flow. A simple 40×40 browser mask trace and Spring bird SVG decoding succeed. Full-size Japanese temple, Spring bird, and Wavy pattern conversion has not yet passed browser parity/performance verification; do not claim parity complete based on the History UI or a page load.

The Rust preprocessing currently also differs from that baseline: it flood-fills edge pixels using average border RGB and a fixed distance threshold, while the backup removes one selected quantized border palette layer. Rust uses VTracer's color layers rather than Potrace's independently traced binary masks. Its resolution clamp and cleanup blur are similar, but this does not make the algorithms equivalent. The Rust app's browser decoder also scales the image to the target resolution before preprocessing, so fixtures should check dimensions and alpha as well as shape.

Do not mark parity complete or re-publish the current ImageTracerJS build as the fix. The rewrite needs an explicit parity decision: port the backup's palette assignment, border-layer selection, and per-layer Potrace-compatible path tracing to WASM, or record and obtain acceptance for a deliberate new baseline. Test with the exact `backup.zip` and the same Japanese temple, Spring bird, and Wavy pattern fixtures; compare alpha masks, layer colors/counts, dimensions, path counts, and rendered pixels. The current Rust/VTracer implementation is an in-progress alternative, not a faithful port of the backup converter.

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
