# Using the app

## Workflow

1. **Load an image** with the file picker or **Load random sample**.
2. Pick a **preset**: Fast, Balanced, or Detailed. Presets only set the main quality controls; everything else stays as you left it.
3. Adjust controls under **More color controls** if needed.
4. Press **Trace image** and compare the result with the original using the slider, zoom, and hover lens.
5. Download the SVG or a raster export, or keep working with layers and post-processing.

## Quality controls

| Control | Default | Effect |
| --- | --- | --- |
| Colors | 8 | Maximum palette layers. Fewer colors mean simpler, smaller SVG. |
| Trace resolution | 900 | Longest edge used for tracing. Higher keeps detail but costs time and memory. |
| Smoothing | 20 | Potrace corner smoothing. Higher is rounder; lower keeps sharp corners. |
| Simplification | 2 | Curve simplification tolerance. Higher removes more nodes. |
| Cleanup | 0 | Blur applied before tracing to suppress noise and speckles. |

Presets: Fast = 5 colors / 600 px / smoothing 40 / simplify 5; Balanced = the
defaults above; Detailed = 18 colors / 1400 px / smoothing 10 / simplify 1 /
cleanup 1.

## Color controls

- **Palette selection**: Balanced keeps common colors; Vivid favors colors that look distinct.
- **Monochrome**: trace a single-ink result.
- **Remove background**: drop the dominant edge color before tracing, useful for logos and stickers.
- **Raster quality / PNG compression / SVG render scale / resize kernel**: engine defaults, stored per engine.

## Engines

See [Engines](https://github.com/aliasfoxkde/img2svg/wiki/Engines). Engine choice is opt-in and saved separately from the
quality settings. Each engine keeps its own advanced defaults in
`localStorage`, so you can tune Sharp and wasm-vips independently.

**Compare engines** traces the same image and settings with both engines and
reports dimensions, path and layer counts, timings, file sizes, whether the SVG
is byte-identical, and a pixel diff split into RGB and alpha.

## Exports

- Vector: SVG, SVGZ, ZIP (SVG + preview), PDF, EPS, DXF.
- Raster: PNG, JPG, WEBP, TIFF at 1x, 2x, 4x, or 8x, subject to a 64-megapixel safety limit.
- Raster exports use the selected engine; the wasm-vips engine also honors the
  per-engine SVG render scale.

## History, layers, and post-processing

- Traces are saved in IndexedDB and grouped by date in the history drawer.
- Color layers can be recolored or hidden.
- Brightness, contrast, saturation, and hue adjustments carry through to exports.

## Privacy

Images are processed locally and are never uploaded. The hosted app stores
history and settings in your browser only; clear site data to remove them.
