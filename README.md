# img2svg

Convert raster images into editable SVG artwork, entirely in the browser. The app is written in Rust and compiled to WebAssembly (Leptos CSR); images are traced on your machine and never uploaded.

## Live demo

- [img2svg-aliasfoxkde.pages.dev](https://img2svg-aliasfoxkde.pages.dev/) (Cloudflare Pages)
- [aliasfoxkde.github.io/img2svg](https://aliasfoxkde.github.io/img2svg/) (GitHub Pages)

Documentation lives in the [Wiki](https://github.com/aliasfoxkde/img2svg/wiki) (sources in [`docs/wiki/`](docs/wiki/)) and [`docs/`](docs/).

## Features

- Two tracing engines: Potrace (per-color binary masks, the default) and VTracer (smooth color regions).
- Up to 256 colors, trace resolution, smoothing, simplification, cleanup, palette mode (balanced or vivid), and edge-background removal.
- Line polish (connect lines, line thickness) and post-processing (speck removal, coordinate precision, brightness, contrast, saturation, hue).
- Color-layer editor: recolor, hide, merge, or delete each traced color.
- Automatic per-image settings, presets, before/after comparison slider, zoom, and a hover detail lens.
- Real SVG gradients for smooth ramps.
- History of recent traces, stored in the browser.
- Export SVG, SVGZ, ZIP, PDF, EPS, DXF, PNG, JPG, WEBP, TIFF, and AVIF.
- Copy complete SVG, CSS and standalone HTML, and create local FireCraft direct-link QR codes.
- Share the current edited SVG through a lossless FireCraft URL or the browser's native share sheet.
- Import PNG, JPG, WEBP, GIF, AVIF, BMP, TIFF, SVG, and JPEG XL (on demand).

## Repository layout

| Path | What it is |
| --- | --- |
| `crates/core` | The tracing engine: decode fallbacks, preprocessing, quantization, Potrace/VTracer, SVG editing, rasterization, export. |
| `crates/web` | The Leptos CSR app (the deployed demo). |
| `crates/server` | Axum HTTP API around the engine. |
| `crates/jxl-decode` | JPEG XL decoder built as a separate on-demand wasm module. |
| `site/`, `server.mjs`, `engine/` | The legacy Node dashboard and static JS app, kept for Sharp comparison and the opt-in wasm-vips engine. |
| `samples/` | Sample artwork and recommended settings (`manifest.json`). |
| `scripts/` | Build and bundle assembly. |

## Build and run the web app

```sh
cargo build -p img2svg-web --target wasm32-unknown-unknown --release
./scripts/assemble-web-dist.sh
# then serve crates/web/dist with any static server
```

`scripts/build-web.sh` runs the same build through Trunk when the host allows it.

## Run the legacy dashboard

```sh
npm ci
npm start
```

Open [http://localhost:3000](http://localhost:3000). Node.js 20 or newer is required. It uses Sharp for conversion and supports the full export set.

## Test

```sh
cargo test -p img2svg-core -p img2svg-server   # engine and API tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

Engine parity for the legacy app: `npm run check:engines` starts a server, compares Sharp against the opt-in wasm-vips engine across every sample, and exits non-zero on mismatched dimensions; `npm run check:wasm-parity` does the same against an already-running server. See [docs/wasm-vips-engine.md](docs/wasm-vips-engine.md).

## Deploy

- GitHub Pages is published by `.github/workflows/deploy-pages.yml` (Trunk build of `crates/web`).
- Cloudflare Pages: `npx wrangler@4.176.0 pages deploy` with the `img2svg-aliasfoxkde` project.
- CI (`.github/workflows/ci.yml`) runs formatting, Clippy with warnings denied, the Rust tests, and a JavaScript syntax check.

## Samples and privacy

Sample files and recommended settings live in `samples/`. Original project artwork is CC0; provenance and license of user-supplied samples are recorded per directory in `manifest.json`. Conversion happens on-device and image files are not uploaded.

## Known limits

- TIFF files compressed with JPEG cannot be decoded; the app reports this instead of producing a broken image.
- A fully transparent image has nothing to trace and is reported as such.
- Potrace smooths each color layer independently; hairline gaps can remain at high-curvature corners.

## License

MIT, see [LICENSE](LICENSE). Sample artwork is CC0 unless noted in `samples/`; third-party components and their notices are listed in `site/vendor/THIRD_PARTY_LICENSES.md` and the vendored directories.
