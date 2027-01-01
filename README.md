# img2svg

Convert raster images into editable SVG artwork, entirely in the browser. The app is written in Rust and compiled to WebAssembly (Leptos CSR); images are traced on your machine and never uploaded.

## Live demo

- [GitHub Pages app](https://aliasfoxkde.github.io/img2svg/) (canonical Rust/WASM release)

Documentation lives in the [Wiki](https://github.com/aliasfoxkde/img2svg/wiki) (sources in [`docs/wiki/`](docs/wiki/)) and [`docs/`](docs/). Current implementation status and validation are tracked in [docs/IMPLEMENTATION-TRACKER.md](docs/IMPLEMENTATION-TRACKER.md).

## Features

- Three tracing engines: Potrace (per-color binary masks, the default), VTracer (smooth color regions), and **Layered Color · experimental** (edge-aware regions with independent per-shape gradients).
- Color-layer count is capped to the source image's detected palette (up to 256 colors), with trace resolution, smoothing, cleanup, palette mode (balanced or vivid), and edge-background removal.
- Optional checkerboard recovery targets enclosed gray grid cells baked into opaque images; Histogram, RGB K-means, and experimental OKLab quantizers are available.
- Line polish (connect lines, line thickness) and post-processing (speck removal, coordinate precision, brightness, contrast, saturation, hue).
- Color-layer editor: compact square-swatch grid supporting live recolor, drag-and-drop color merging (mouse and touch), hide, delete (including gradient stops), and full reset.
- Direct **SVG / SVGZ import** into Vector Preview via button or drag-and-drop to tweak colors, post-processing, and re-export existing vectors.
- Responsive desktop and mobile workspace with pill panel tabs, single-row mobile export controls, horizontal/vertical preview resize buttons, and swipe-to-open History.
- Automatic per-image settings, presets, before/after comparison slider, zoom, and a hover detail lens.
- Real SVG gradients for smooth ramps.
- History of recent traces, stored in the browser.
- Installable PWA with an offline-cached app shell, browser-local conversion, and OS file opening where supported.
- Browse the complete built-in sample catalog; the palette control reports an image-specific maximum.
- Export SVG, SVGZ, ZIP, PDF, EPS, DXF, PNG, JPG, WEBP, TIFF, and AVIF.
- Copy complete SVG, CSS and standalone HTML, and create local FireCraft direct-link QR codes.
- Share the current edited SVG through a lossless FireCraft URL or the browser's native share sheet.
- Show the generated SVG's UTF-8 file size before export.
- Import PNG, JPG, WEBP, GIF, AVIF, BMP, TIFF, SVG, SVGZ, and JPEG XL (on demand).

## Repository layout

| Path | What it is |
| --- | --- |
| `crates/core` | The tracing engine: decode fallbacks, preprocessing, quantization, Potrace/VTracer/Layered Color, SVG editing, rasterization, export. |
| `crates/web` | The Leptos CSR app (the deployed demo). |
| `crates/server` | Axum HTTP API around the engine. |
| `crates/cli` | Native `img2svg` command-line converter. |
| `crates/mcp` | MCP stdio server with `convert_image` and `edit_svg` tools. |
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
For live Rust/WASM development, run `trunk serve` from `crates/web` (usually
<http://127.0.0.1:8080>).

## Run the legacy dashboard

```sh
npm ci
npm start
```

Open [http://localhost:3000](http://localhost:3000). Node.js 20 or newer is required. This is the separate legacy Node/Sharp dashboard, not the Rust/WASM app deployed on GitHub Pages.

## API, CLI and MCP

The Rust API server, CLI and MCP server all call the same `img2svg-core` conversion engine. The Pages demo remains a static, browser-side app; it does not host the HTTP API.

```sh
# HTTP API at http://127.0.0.1:3000
cargo run --locked -p img2svg-server

# Native CLI
cargo run --locked -p img2svg-cli -- --input input.png --output output.svg

# MCP stdio server (configure with your MCP client)
cargo run --locked -p img2svg-mcp --release
```

See [docs/api.md](docs/api.md) for routes, limits, CLI settings and MCP tool details.

## Test

```sh
cargo test --locked -p img2svg-core -p img2svg-server -p img2svg-cli -p img2svg-mcp
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

Engine parity for the legacy app: `npm run check:engines` starts a server, compares Sharp against the opt-in wasm-vips engine across every sample, and exits non-zero on mismatched dimensions; `npm run check:wasm-parity` does the same against an already-running server. See [docs/wasm-vips-engine.md](docs/wasm-vips-engine.md).

## Deploy

- GitHub Pages is published by `.github/workflows/deploy-pages.yml` (Trunk build of `crates/web`).
- The current app and every stable release tag have distinct URLs under `https://aliasfoxkde.github.io/img2svg/` and `https://aliasfoxkde.github.io/img2svg/releases/<tag>/`. The selector labels the current build with its Cargo version and links to archived release builds.
- CI (`.github/workflows/ci.yml`) runs formatting, Clippy with warnings denied, the Rust tests, and a JavaScript syntax check.

## Samples and privacy

Sample files and recommended settings live in `samples/`. Original project artwork is CC0; provenance and license of user-supplied samples are recorded per directory in `manifest.json`. Conversion happens on-device and image files are not uploaded.

## Known limits

- TIFF files compressed with JPEG cannot be decoded; the app reports this instead of producing a broken image.
- A fully transparent image has nothing to trace and is reported as such.
- Potrace smooths each color layer independently; hairline gaps can remain at high-curvature corners.

## License

MIT, see [LICENSE](LICENSE). Sample artwork is CC0 unless noted in `samples/`; third-party components and their notices are listed in `site/vendor/THIRD_PARTY_LICENSES.md` and the vendored directories.
