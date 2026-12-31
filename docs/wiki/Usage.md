# Using the app

## Workflow

1. Load an image with the file picker, drag and drop, or choose **Paste image from clipboard** from the Source Image context menu. Right-click Source Image to open its actions; keyboard users can focus it and press Shift+F10 or the Context Menu key.
2. Pick Fast, Balanced, or Detailed. Tracing and the auto-profile path use a 700 px maximum longest edge and preserve the source aspect ratio. The original uploaded file remains available from **Download original image**.
3. Change the main controls or open **Optional parameters** to tune **Remove tiny details**.
4. Press **Trace Image** and compare the result with the original using the slider, zoom, and hover lens.
5. Download the SVG or another export, copy SVG/CSS/HTML, or open the Share disclosure for QR and FireCraft actions.

## Quality controls

| Control | Default | Effect |
| --- | --- | --- |
| Colors | 8 | Maximum palette layers. Fewer colors mean simpler, smaller SVG. |
| Trace resolution | 700 px | Maximum longest edge used for tracing. Smaller sources keep their original dimensions. |
| Smoothing | 20 | Potrace corner smoothing. Higher is rounder; lower keeps sharp corners. |
| Remove tiny details | 10, under Optional parameters | Speck filter used by the tracers. Higher values can remove more small disconnected details and speed tracing; lower values preserve more fine detail. |
| Cleanup | 0 | Blur applied before tracing to suppress noise and speckles. |

Presets: Fast = 5 colors / 600 px / smoothing 40 / tiny-detail filter 10; Balanced = 8 colors / 700 px / smoothing 20 / filter 10; Detailed = 18 colors / 700 px / smoothing 10 / filter 1 / cleanup 1.

The tiny-detail filter removes isolated specks; it can also affect thin marks and small holes. Keep it at 10 for the faster default, then lower it when a source depends on small detached features.

## Color controls

- **Palette selection**: Balanced keeps common colors; Vivid favors colors that look distinct.
- **Tracer**: Layered Color · experimental segments edge-aware shapes before palette quantization and fits an independent SVG linear or radial gradient to each qualifying smooth region. Ordinary solid regions stay editable paths. It is available in the browser and through the shared Rust settings as `tracer: "layered_color"`.
- **Monochrome**: trace a single-ink result.
- **Remove background**: auto-suggested only for opaque images with a very uniform, strongly matching border. You can turn it on or off manually.
- **Input contrast, brightness, and threshold**: optional pre-processing controls.

## Share and clipboard

- Right-click Source Image to paste an image from the system clipboard, copy the source image as PNG, download the original file, or clear the selection. Clipboard access requires a secure context and browser permission.
- **Copy SVG**, **Copy CSS**, and **Copy HTML** use the current final edited SVG. FireCraft links preserve its SVG bytes exactly.
- The QR preview is generated locally and can be downloaded as SVG or PNG.

## Exports

- Vector: SVG, SVGZ, ZIP (SVG + preview), PDF, EPS, DXF.
- Raster: PNG, JPG, WEBP, TIFF at 1x, 2x, 4x, or 8x, subject to a 64-megapixel safety limit.

## History, layers, and post-processing

- Traces are saved in browser storage and grouped by date in the history drawer.
- Color layers can be recolored or hidden.
- Brightness, contrast, saturation, and hue adjustments carry through to exports.

## Privacy

Images are processed locally and are never uploaded. The hosted app stores history and settings in your browser only; clear site data to remove them.

When installed as a PWA, supported browsers can open image files from the operating system's file menu or file manager. Browsers without the File Handling API keep using the normal file picker and drag-and-drop controls.
