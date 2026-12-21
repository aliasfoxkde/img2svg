# Architecture

## Pipeline

```text
file / blob
  -> decode        browser codecs first (EXIF orientation, ICC), Rust decoders as fallback
  -> prepare       background removal, blur, resize, gradient detection, palette, assignments
  -> trace         Potrace per color layer (default) or VTracer
  -> post-process  speck removal, coordinate precision
  -> edit          color layers (recolor/hide/merge/delete), brightness/contrast/saturation/hue
  -> export        SVG, SVGZ, ZIP, PDF, EPS, DXF, PNG, JPG, WEBP, TIFF, AVIF
```

## Crates

- `crates/core`: all engine logic, no DOM. `preprocess` (resize, palette, layers, background),
  `gradient`, `trace` (entry point and VTracer), `svg` (path parsing, transforms, cleanup),
  `edit` (layer and color edits), `raster` (rasterization for raster exports), `export`
  (format writers), `settings` and `auto` (types and per-image detection).
- `crates/web`: the Leptos CSR app. Browser-only concerns live here: decoding through
  canvas, the tracing Web Worker, history in localStorage, downloads, and the UI.
- `crates/server`: axum API over the same engine for the legacy dashboard.
- `crates/jxl-decode`: JPEG XL decoder compiled as its own wasm module and loaded on demand.

## Web worker protocol

The main thread posts `{width, height, data, settings}` to the worker. The worker replies with
`{svg}` or `{error}`. Tracing never blocks the UI; the progress bar is driven by the worker
lifecycle on the main thread.

## Design decisions

- **Match Sharp's behavior, don't port Sharp.** libvips is a native C stack; the browser path
  uses browser codecs with Rust fallbacks and premultiplied-alpha resizing.
- **Potrace is the default** because it reproduces the original converter's per-layer masks;
  VTracer is offered for smoother color regions.
- **The palette is weighted k-means** seeded by weight and color distance, refined with Lloyd
  iterations, and merged within 12 RGB units. This replaced raw histogram top-N, which
  produced duplicate near-black and near-white layers.
- **Layer overlap is confined to the traced silhouette.** Neighboring Potrace contours are
  smoothed independently and can leave hairline gaps; overlapping only inside the silhouette
  closes them without growing the outer shape.
