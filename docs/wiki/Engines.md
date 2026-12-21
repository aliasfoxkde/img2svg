# Engines

img2svg can run its image pipeline on more than one implementation. The engine
is opt-in; the previous default stays in place unless you change it.

| Engine | Runs in | Role |
| --- | --- | --- |
| Rust/WASM core (`crates/core`) | Browser | The production tracing pipeline of the Rust app. |
| Browser canvas | Browser | Image decode and 2D canvas resize for the `site/` PWA. |
| Sharp | Node | Native libvips on the local dashboard; the reference implementation. |
| wasm-vips | Node and browser | libvips compiled to WebAssembly, for comparison and validation. |

## wasm-vips

wasm-vips is the same libvips library compiled with Emscripten. It is useful for
checking whether a difference comes from the tracing code or from the image
decode/resize step, and for tuning engine-specific defaults without touching
the default path.

- Opt-in under **More color controls → Processing engine**.
- Per-engine defaults (resize kernel, raster quality, PNG compression, SVG
  render scale) are stored in `localStorage` under `img2svg-engine-options-v1`.
- **Compare engines** reports dimensions, path and layer counts, timings, file
  sizes, SVG identity, and RGB/alpha pixel diff.
- In the browser it needs `SharedArrayBuffer`, so the page must be
  cross-origin isolated. The service worker adds `Cross-Origin-Opener-Policy:
  same-origin` and `Cross-Origin-Embedder-Policy: require-corp`; the app reloads
  once after the worker installs. Without isolation the engine reports a clear
  error and the canvas engine keeps working.
- WebAssembly memory grows to a high-water mark and is not returned to the OS.
  Concurrency is capped at 4 workers by default (`WASM_VIPS_CONCURRENCY` on the
  Node server) to bound it. There is no per-trace leak: libvips' tracked
  allocator returns to zero active allocations after each trace.

The full technical notes, build instructions, and measured memory numbers are
in [`docs/wasm-vips-engine.md`](https://github.com/aliasfoxkde/img2svg/blob/main/docs/wasm-vips-engine.md).

## Why Sharp cannot be compiled to WebAssembly

Sharp is a native N-API addon around libvips, so the WebAssembly form is
wasm-vips (libvips itself), and the adapter mirrors the Sharp calls the app uses.

## Parity checks

```sh
npm run check:engines    # starts its own server on port 3123
npm run check:wasm-parity  # against an already running server on port 3000
```

This compares every sample through both Node engines and exits non-zero when an
engine errors or output dimensions disagree. Pass `--resolution`, `--colors`, or
explicit file paths after `--` to narrow the run.
