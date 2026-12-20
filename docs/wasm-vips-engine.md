# wasm-vips comparison engine

The local dashboard can run the conversion pipeline on either engine:

| Engine | What it is | Where it runs |
| --- | --- | --- |
| `sharp` (default) | Sharp's native libvips | Node server |
| `wasm-vips` | libvips compiled to WebAssembly with Emscripten | Node server, and the static bundle is shipped in `site/vendor/wasm-vips/` |

The engine is opt-in: pick **wasm-vips** under *More color controls → Processing engine*. Sharp stays the default, so existing behavior is unchanged unless the option is selected. The same setting is accepted by `/api/vectorize` and `/api/convert` (`engine` form field, or `engine` in the JSON export body).

Sharp itself cannot be compiled to WebAssembly: it is a native N-API addon around libvips. The WebAssembly comparison engine is therefore libvips compiled with Emscripten (wasm-vips), and `engine/wasm-vips-engine.mjs` mirrors the Sharp calls this app uses: autorotate, optional grayscale and blur, downsize-only resize, alpha handling, raw pixels, PNG mask encoding, and SVG raster export.

The engine is wired into the local dashboard, not the static Pages app: wasm-vips needs `SharedArrayBuffer`, which browsers expose only to cross-origin-isolated pages (`Cross-Origin-Opener-Policy: same-origin` plus `Cross-Origin-Embedder-Policy: require-corp`). A controlled host can send those headers; the GitHub Pages deployment cannot. The bundle is still shipped in `site/vendor/` so a controlled host or a service-worker header shim can load it later.

## Comparison tooling

**Compare engines** in the dashboard posts the selected image and settings to `/api/compare`, which traces it once with each engine and reports:

- output dimensions, path count, and layer color count
- trace time, SVG render time, SVG bytes, and rendered PNG bytes
- pixel diff between the two rendered previews: changed pixel ratio, ratio differing by more than 8 levels, mean RGB error, mean alpha error, and maximum channel delta

The diff separates RGB from alpha because Sharp's SVG renderer (librsvg) and wasm-vips' renderer (resvg) antialias and blend differently even when the traced SVG is byte-identical. Identical SVG bytes with a non-zero diff means the difference is in rendering, not tracing. A dimension mismatch is reported as its own finding.

The same comparison runs over every sample from the command line against a running server:

```sh
npm start                          # in one shell
npm run check:wasm-parity          # or: node scripts/check-wasm-parity.mjs --base http://localhost:3100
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

`engine/index.mjs` loads the Node ESM bundle lazily, so the WebAssembly binary is only fetched when wasm-vips is selected. The resvg side module is passed through `dynamicLibraries`; without it SVG load and raster export fail with `no such operation svgload_buffer`.

The upstream binding's `writeToMemory` does not release its native buffer, so each wasm-vips trace leaks a few megabytes inside the WebAssembly heap. That is acceptable for an opt-in comparison engine but is another reason Sharp stays the default.
