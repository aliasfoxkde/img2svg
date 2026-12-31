# Getting started

## Use the hosted app

Open [img2svg on GitHub Pages](https://aliasfoxkde.github.io/img2svg/),
drop in an image or load a sample, pick a preset, and trace. Conversion happens
in the browser; nothing is uploaded.

## Run the local dashboard

Requirements: Node.js 20 or newer.

```sh
npm ci
npm start
```

Open <http://localhost:3000>. This runs the legacy Node dashboard and serves the full-quality converter
(Sharp by default) plus exports in every supported format, with an optional
wasm-vips engine for comparison.

To run the deployed Rust/WASM app locally, use `trunk serve` from `crates/web`
or build `crates/web/dist` with `scripts/build-web.sh` and serve that directory.

## Build the browser apps

### Rust CSR app (`crates/web`)

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli wasm-opt   # versions matching Cargo.lock / Binaryen
scripts/build-web.sh                     # trunk build --release
# or, offline:
cargo build -p img2svg-web --target wasm32-unknown-unknown --release
scripts/assemble-web-dist.sh
```

The output lands in `crates/web/dist`. Serve it over HTTP (a service worker and
ES modules do not work from `file://`), for example with
`python3 -m http.server 4180 --bind 127.0.0.1 --directory crates/web/dist`.

### Legacy PWA (`site/`)

Use `npm start` to run the legacy dashboard locally.

## First trace

1. Load an image with **Choose image** or **Load random sample**.
2. Leave the **Balanced** preset selected.
3. Press **Trace image**.
4. Compare the preview, then download SVG or a raster export.

If a trace looks wrong, try a higher trace resolution, fewer colors, or less
cleanup. See [Usage](https://github.com/aliasfoxkde/img2svg/wiki/Usage) for what each control does.
