# img2svg

Convert raster images into editable SVG artwork. The demo is a client-side progressive web app: images are traced in your browser and are not uploaded to a server.

## Live demo

The live demo is [img2svg-aliasfoxkde.pages.dev](https://img2svg-aliasfoxkde.pages.dev/). GitHub Pages is also configured to publish the static app from `site/` when changes reach `main`.

## Run locally

`npm start` serves the local dashboard and conversion API at `http://localhost:3000/`. The local dashboard uses Potrace and Sharp for conversion and supports the complete export set.

```sh
npm install
npm start
```

Open [http://localhost:3000](http://localhost:3000). Node.js 20 or newer is required.

## Deploy to GitHub Pages

The browser app lives in `site/`. Image decoding, tracing, previews, and exports run on the user's device. It exports SVG, SVGZ, ZIP, PDF, PNG, JPG, WEBP, TIFF, EPS, and DXF. The service worker caches the app, its export libraries, and sample images for offline use after the first successful load. Browser tracing now uses the same Potrace implementation and per-color binary masks as the local converter; browser Canvas decoding and resizing can still cause small pixel differences from Sharp.

The `Deploy GitHub Pages` workflow publishes `site/` on pushes to `main` and can also be started manually from the repository's **Actions** tab. For a fork, enable Pages in **Settings > Pages** and select **GitHub Actions** as the build and deployment source.

To preview the static app locally, run:

```sh
npm run pages:dev
```

Cloudflare Pages deployment uses the `img2svg-aliasfoxkde` project. With the build token available in the environment, deploy with:

```sh
CLOUDFLARE_API_TOKEN="$CLOUDFLARE_BUILD_TOKEN" npm run pages:deploy
```

The browser Potrace WASM bundle and its GPL-2.0 license notice are vendored in `site/vendor/` and cached by the service worker for offline use.

## Features

- Fast, balanced, and detailed presets; color depth, trace resolution, smoothing, simplification, cleanup, palette, grayscale, and edge-background controls.
- Optional wasm-vips engine (libvips compiled to WebAssembly): opt-in in both the browser app and the local dashboard, with per-engine defaults and a Sharp-vs-wasm comparison report. Client-side use needs cross-origin isolation, which the service worker provides on static hosting. See [docs/wasm-vips-engine.md](docs/wasm-vips-engine.md).
- Random sample artwork with recommended settings, a before/after comparison slider, zoom, and hover detail lens.
- Browser PWA: trace history in the Vector preview tabs, with load, pop-out preview, download, and details actions. History is stored in IndexedDB and grouped by date.
- Browser PWA: color-layer replacement and visibility controls, plus brightness, contrast, saturation, and hue post-processing carried into exports.
- Browser PWA: raster exports at 1×, 2×, 4×, or 8× resolution, subject to a 64-megapixel safety limit.
- Open a full-size SVG preview beside the SVG download; find the other export formats in their own centered section.
- Reset to defaults and drag-and-drop image input.
- Browser demo works without an app server or account. Image files are not uploaded.

## Samples and privacy

Sample files and recommended settings are in `samples/` for the local app and `site/samples/` for the browser demo. Original project artwork is CC0. The provenance and license of user-supplied samples are recorded in each directory's `manifest.json`; some entries have no license information. Browser conversion happens on-device. Third-party browser libraries and their license notices are vendored in `site/vendor/` and cached by the service worker.

## Implementation

The local dashboard uses the Node conversion API, Potrace, and Sharp. The static Pages app uses Potrace WASM with the same palette assignment, edge-layer removal, and per-color mask flow in the browser, with browser-side format libraries. Rasterization and resize details differ between Sharp and Canvas. It does not need a paid account or conversion server.

The opt-in wasm-vips engine and its Sharp parity check are documented in [docs/wasm-vips-engine.md](docs/wasm-vips-engine.md); `npm run check:wasm-parity` compares both engines through a running local server.
