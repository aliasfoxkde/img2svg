# img2svg

img2svg turns raster images into clean, color-layered SVG. It quantizes the
image into a palette, traces each color mask with Potrace, and stacks the layers
back into an editable vector file. Everything runs on your device.

- Live demo: [img2svg-aliasfoxkde.pages.dev](https://img2svg-aliasfoxkde.pages.dev/)
- Source: [github.com/aliasfoxkde/img2svg](https://github.com/aliasfoxkde/img2svg)

## Pages

- [Getting started](https://github.com/aliasfoxkde/img2svg/wiki/Getting-Started): run the browser app or the local dashboard.
- [Using the app](https://github.com/aliasfoxkde/img2svg/wiki/Usage): presets, controls, engines, exports, history.
- [Engines](https://github.com/aliasfoxkde/img2svg/wiki/Engines): Sharp, canvas, wasm-vips, and the Rust core.
- [Development](https://github.com/aliasfoxkde/img2svg/wiki/Development): layout, checks, builds, and deployment.
- [FAQ](https://github.com/aliasfoxkde/img2svg/wiki/FAQ): privacy, formats, offline use, and common questions.

## At a glance

- Browser app: Rust/WASM (`crates/web`) plus the legacy `site/` PWA.
- Local dashboard: Node server (`server.mjs`) using Sharp.
- Opt-in wasm-vips engine: libvips compiled to WebAssembly, usable in the
  browser and on the server.
- Exports: SVG, SVGZ, ZIP, PDF, PNG, JPG, WEBP, TIFF, EPS, and DXF.
- License: MIT. Contributions follow the
  [Code of Conduct](https://github.com/aliasfoxkde/img2svg/blob/main/.github/CODE_OF_CONDUCT.md)
  and [Contributing guide](https://github.com/aliasfoxkde/img2svg/blob/main/.github/CONTRIBUTING.md).
