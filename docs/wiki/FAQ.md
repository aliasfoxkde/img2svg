# FAQ

## Does my image leave my device?

No. The browser app decodes, traces, previews, and exports locally. History and
settings stay in your browser (IndexedDB and `localStorage`). The local
dashboard runs on localhost. There are no analytics uploads of image content.

## Why does selecting wasm-vips reload the page?

wasm-vips uses threads and `SharedArrayBuffer`, which browsers only expose to
cross-origin-isolated pages. Static hosts such as GitHub Pages cannot send the
required `Cross-Origin-Opener-Policy` and `Cross-Origin-Embedder-Policy` headers,
so the service worker adds them. The first selection reloads once after the
worker installs; after that the page is isolated.

## Why do Sharp and wasm-vips produce slightly different output?

They are the same libvips library in different builds, but the SVG renderers
differ: Sharp uses librsvg, wasm-vips uses resvg. Antialiasing and alpha blending
differ even when the traced SVG is byte-identical. Use **Compare engines**: if it
reports the SVG as identical, the difference is rendering, not tracing. Resize
kernels, blur implementations, and grayscale conversion can also differ.

## Which input formats are supported?

PNG, JPG, WEBP, GIF, AVIF, BMP, TIFF, SVG, and JPEG XL (decoded on demand) in the
Rust app. The legacy PWA and local dashboard accept what the browser and Sharp
can read. TIFF files compressed with JPEG are rejected with a clear message.

## Which exports are available?

SVG, SVGZ, ZIP, PDF, EPS, DXF, PNG, JPG, WEBP, TIFF, and AVIF. Raster exports are
offered at 1x, 2x, 4x, or 8x, subject to a 64-megapixel safety limit.

## Does it work offline?

Yes, after one successful load: the PWA service worker caches the app, export
libraries, and samples. The wasm-vips binary is cached on first use.

## Why does a fully transparent image fail?

There is nothing to trace. The app reports it instead of returning an empty SVG.

## Why are there hairline gaps between layers?

Potrace smooths each color layer independently, so adjacent layers can disagree
at high-curvature corners. Line polish and layer merging help; lowering
smoothing or raising resolution can too.

## How do I report a bug or a security issue?

Bugs: use the issue templates. Security: follow
[SECURITY.md](https://github.com/aliasfoxkde/img2svg/blob/main/.github/SECURITY.md)
and report privately.
