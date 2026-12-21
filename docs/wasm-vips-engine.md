# wasm-vips comparison engine

The app can run the conversion pipeline on either engine:

| Engine | What it is | Where it runs |
| --- | --- | --- |
| `sharp` (default on the local dashboard) | Sharp's native libvips | Node server |
| `canvas` (default in the browser app) | Browser image decode and 2D canvas | Browser |
| `wasm-vips` | libvips compiled to WebAssembly with Emscripten | Node server and browser; static bundle in `site/vendor/wasm-vips/` |

The engine is opt-in: pick **wasm-vips** under *More color controls → Processing engine* in either app. The previous engine stays the default, so existing behavior is unchanged unless the option is selected. The Node setting is accepted by `/api/vectorize` and `/api/convert` (`engine` form field, or `engine` in the JSON export body).

Sharp itself cannot be compiled to WebAssembly: it is a native N-API addon around libvips. The WebAssembly comparison engine is therefore libvips compiled with Emscripten (wasm-vips), and `site/wasm-vips-engine.mjs` mirrors the Sharp calls this app uses: autorotate, optional grayscale and blur, downsize-only resize, alpha handling, raw pixels, PNG mask encoding, and SVG raster export.

Client-side rendering works: wasm-vips runs in the `site/` PWA for decoding, tracing input, and raster exports (the Rust CSR app in `crates/web` keeps its own pipeline). It needs `SharedArrayBuffer`, which browsers expose only to cross-origin-isolated pages (`Cross-Origin-Opener-Policy: same-origin` plus `Cross-Origin-Embedder-Policy: require-corp`). GitHub Pages cannot send those headers, so `site/sw.js` adds them to navigation responses; the app reloads once after the service worker installs, then reports `crossOriginIsolated: true`. Without isolation the engine refuses to start with a clear message and the canvas engine keeps working.

## Per-engine options

*Engine defaults* stores options per engine in `localStorage` (`img2svg-engine-options-v1`), so each engine can be tuned independently:

| Option | Sharp | wasm-vips | Browser canvas |
| --- | --- | --- | --- |
| Resize kernel | yes | yes | ignored |
| Raster quality | yes | yes | JPEG/WebP quality |
| PNG compression | yes | yes | ignored |
| SVG render scale | yes | yes | ignored |

Trace, raster export, and Compare read the selected engine's defaults. The Node engine also caps wasm concurrency at 4 workers (`WASM_VIPS_CONCURRENCY` overrides it) to bound WebAssembly memory.

## Comparison tooling

**Compare engines** in the dashboard posts the selected image and settings to `/api/compare`, which traces it once with each engine and reports:

- output dimensions, path count, and layer color count
- trace time, SVG render time, SVG bytes, and rendered PNG bytes
- pixel diff between the two rendered previews: changed pixel ratio, ratio differing by more than 8 levels, mean RGB error, mean alpha error, and maximum channel delta

The diff separates RGB from alpha because Sharp's SVG renderer (librsvg) and wasm-vips' renderer (resvg) antialias and blend differently even when the traced SVG is byte-identical. Identical SVG bytes with a non-zero diff means the difference is in rendering, not tracing. A dimension mismatch is reported as its own finding.

The same comparison runs over every sample from the command line:

```sh
npm run check:engines              # starts its own server on port 3123
# or, against an already running server:
npm run check:wasm-parity          # defaults to http://localhost:3000
```

It prints one row per image (dimensions, whether the traced SVG is identical, RGB/alpha diff, trace times) and exits non-zero if an engine errors or the engines disagree on output dimensions. Pass `--resolution`, `--colors`, or explicit file paths to narrow or widen the run.

## Build

`site/vendor/wasm-vips/` is a static bundle: the JS loaders, `vips.wasm`, the resvg side module, and the upstream license notices. Rebuild it from source with:

```sh
DOCKER_CONTEXT=default npm run build:wasm-vips
```

The script clones [kleisauke/wasm-vips](https://github.com/kleisauke/wasm-vips) at the pinned tag into `/tmp/wasm-vips-build`, builds the Emscripten toolchain image, compiles libvips and its dependencies, and copies the output into `site/vendor/wasm-vips/`. JXL, AVIF, and UltraHDR are disabled to keep the build short; SVG (resvg), PNG, JPEG, WebP, TIFF, and GIF remain enabled.

Docker bind mounts resolve on the daemon host. When the default Docker context is remote, set `DOCKER_CONTEXT` to a local context (or `DOCKER_CONTEXT=` to use the current one).

## Loading

`engine/index.mjs` loads the Node ESM bundle lazily, and the browser app imports `site/vendor/wasm-vips/vips-es6.js` only when the wasm engine is selected, so the WebAssembly binary is never fetched for the default engines. The shared adapter is `site/wasm-vips-engine.mjs` (Node and browser). The resvg side module is passed through `dynamicLibraries`; without it SVG load and raster export fail with `no such operation svgload_buffer`.

wasm-vips uses WebAssembly linear memory, which grows to a high-water mark and is never returned to the OS. libvips' tracked allocator returns to zero active allocations after every trace, so there is no per-trace leak; the footprint is the 256 MB initial heap plus worker and processing buffers. Measured Node RSS after 100 traces of a 300 px decode: about 240 MB at concurrency 1, 340 MB at 4, and 660 MB at 16.
