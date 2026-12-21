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
  (format writers), `settings` and `auto` (types and per-image detection), and
  `vector_polish` (reversible, exact-only cleanup; advanced curve fitting remains gated).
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
- **New `Settings` fields** (defaulting to classic NPM converter behavior): `seam_overlap`
  (`0`–`2` px, default `0` so thin strokes stay crisp), `alphamax` (`0.0`–`1.334`, default `1.0`),
  `turnpolicy` (`0`–`6`, default `4`), `quantizer` (`histogram` or `kmeans`, default `histogram`),
  and `invert` (`bool`, default `false`).
- **Layer overlap is optional and confined to the traced silhouette.** Neighboring Potrace contours
  are smoothed independently and can leave hairline gaps; setting `seam_overlap > 0` overlaps only
  inside the silhouette to close them without growing the outer shape.
- **Exports:** `minify_svg` strips internal `data-*` attributes and inter-tag whitespace for smaller
  SVG/SVGZ downloads. Vector exports (`PDF`, `EPS`, `DXF`) omit paths marked `display="none"`.
- **Edited SVG is the export/share source:** the `svg_text` state is rebuilt from the immutable
  traced `base_svg` after current color, layer and adjustment edits, then drives Preview, downloads,
  Copy SVG/CSS/HTML and FireCraft actions. FireCraft links use lossless SVG minification only;
  payloads over the 500,000-byte direct-link policy fail with an actionable message. The separate
  FireCraft message bridge checks its 16 MiB import limit before opening a popup.
- **QR codes are local:** the web crate uses Nayuki's MIT-licensed `qrcodegen` at error-correction
  M, emits a four-module quiet zone, and downloads vector SVG or integer-module-scale PNG. QR
  payloads are the same FireCraft direct-import URL; no QR service or artwork upload is involved.
