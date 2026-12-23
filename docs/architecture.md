# Architecture

## Pipeline

```text
file / blob
  -> decode        browser codecs first (EXIF orientation, ICC), Rust decoders as fallback
  -> prepare       background removal, blur, resize, gradient detection, palette, assignments
  -> trace         Potrace per color layer (default) or VTracer (currently Cutout hierarchy)
  -> normalize     SVG path parsing / arc-to-cubic normalization
  -> polish       optional exact-only Vector Polish pass; curve fitting/topology work is still open
  -> post-process  speck removal, smoothing/simplification and coordinate formatting
  -> edit          color layers (recolor/hide/merge/delete), brightness/contrast/saturation/hue
  -> export        SVG, SVGZ, ZIP, PDF, EPS, DXF, PNG, JPG, WEBP, TIFF, AVIF
```

## Crates

- `crates/core`: all engine logic, no DOM. `preprocess` (resize, palette, layers, background),
  `gradient`, `trace` (entry point and VTracer), `svg` (path parsing, transforms, cleanup),
  `edit` (layer and color edits), `raster` (rasterization for raster exports), `export`
  (format writers), `settings` and `auto` (types and per-image detection), and
  `vector_polish` (reversible, exact-only cleanup; curve fitting and topology-aware optimization remain open).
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
- **Potrace is the default** because it reproduces the per-color mask workflow. VTracer is offered for region-based output; its current hierarchy is hard-coded to Cutout. Editable Stacked versus Cutout/coverage output should become an explicit output-intent choice after corpus validation.
- **New `Settings` fields** (defaulting to classic NPM converter behavior): `seam_overlap`
  (`0`–`2` px, default `0` so thin strokes stay crisp), `alphamax` (`0.0`–`1.334`, default `1.0`),
  `turnpolicy` (`0`–`6`, default `4`), `quantizer` (`histogram` or `kmeans`, default `histogram`),
  and `invert` (`bool`, default `false`). Current audit note: the Quantizer value is stored in settings/UI but is not yet consumed by palette_for(); wire it and test it or remove the unused option.
- **Layer overlap is optional and confined to the traced silhouette.** Neighboring Potrace contours
  are smoothed independently and can leave hairline gaps; setting `seam_overlap > 0` overlaps only
  inside the silhouette to close them without growing the outer shape.
- **Exports:** `minify_svg` strips internal `data-*` attributes and inter-tag whitespace for smaller
  SVG/SVGZ downloads. Vector exports (`PDF`, `EPS`, `DXF`) omit paths marked `display="none"`.
- **Edited SVG is the export/share source:** the `svg_text` state is rebuilt from immutable traced `base_svg` after current geometry and color/layer edits, then drives Preview, downloads, Copy SVG/CSS/HTML and FireCraft actions. The current share builder base64url-encodes the exact SVG string passed to it; it does not add another minification or geometry pass. Direct URLs have a 500,000-byte SVG input policy. Larger current-session imports use the FireCraft version-1 message bridge up to 16 MiB; larger payloads are rejected with a Download SVG alternative.
- **QR codes are local:** the web crate uses Nayuki's MIT-licensed `qrcodegen` at error-correction
  M, emits a four-module quiet zone, and downloads vector SVG or integer-module-scale PNG. QR
  payloads are the same FireCraft direct-import URL; no QR service or artwork upload is involved.


## Output quality and resource policy

- The current default trace resolution is 700 px; the current manual maximum is 1,500 px. Auto profiles choose a starting range around 500–700 px. Do not treat the maximum as the automatic default.
- The current Vector Polish implementation is exact-only and opt-in. The next geometry engine must retain raw trace output, preserve fill/stroke semantics and validate topology before accepting approximations.
- Editable SVG, Optimized SVG and Cut/Plotter SVG are separate output intents. See planning/vector-polish/OUTPUT-QUALITY.md for grouping, stable IDs, paint-order and VTracer Stacked/Cutout requirements.
- SVG color-layer grouping must preserve painter's order. Do not sort all paths by color and move them into groups without proving that occlusion does not change.
- A current correctness defect remains in post_process_paths(): when smoothing or simplification runs, updated path coordinates are emitted with whole-unit rounding. Resolve this before tuning cleanup defaults.
- The current small-subpath area estimate uses path-segment endpoints and is not cubic-aware. Distinguish filled geometry from stroke-only paths before deleting small components.
- The 10 MB compressed upload limit is not a decoded-memory limit. Apply checked pixel arithmetic and decoder/browser resource budgets before large RGBA allocations.
- Instrument decode, resize, preprocess, palette, masks, trace, polish, editing and export before optimizing allocations, morphology or SIMD.
- Full current implementation findings, branch/CI status and follow-up priorities are maintained in planning/vector-polish/CURRENT-STATE-AUDIT-2026-12-23.md.
