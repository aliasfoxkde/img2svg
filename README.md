# Image to Vector

Convert raster images into editable SVG artwork. The demo is a client-side progressive web app: images are traced in your browser and are not uploaded to a server.

## Live demo

The live demo is [img2svg-aliasfoxkde.pages.dev](https://img2svg-aliasfoxkde.pages.dev/). GitHub Pages is also configured to publish the static app from `site/` when changes reach `main`.

## Run locally

`npm start` serves the same client-side app used by the hosted sites at `http://localhost:3000/`. Tracing and exports run in the browser; the local server only hosts the app files for development.

```sh
npm install
npm start
```

Open [http://localhost:3000](http://localhost:3000). Node.js 20 or newer is required.

## Deploy to GitHub Pages

The browser app lives in `site/`. Image decoding, tracing, transparency handling, previews, and exports all run on the user's device. It exports SVG, SVGZ, ZIP, PDF, PNG, JPG, WEBP, TIFF, EPS, and DXF. The service worker caches the app, its export libraries, and sample images for offline use after the first successful load.

The `Deploy GitHub Pages` workflow publishes `site/` on pushes to `main` and can also be started manually from the repository's **Actions** tab. For a fork, enable Pages in **Settings > Pages** and select **GitHub Actions** as the build and deployment source.

To preview the static app locally, run:

```sh
npm run pages:dev
```

Cloudflare Pages deployment uses the `img2svg-aliasfoxkde` project. With the build token available in the environment, deploy with:

```sh
CLOUDFLARE_API_TOKEN="$CLOUDFLARE_BUILD_TOKEN" npm run pages:deploy
```

## Features

- Fast, balanced, and detailed presets; color depth, trace resolution, smoothing, simplification, cleanup, palette, grayscale, and edge-background controls.
- Random sample artwork with recommended settings, a before/after comparison slider, zoom, and hover detail lens.
- Device-local trace history in the Vector preview tabs, with load, pop-out preview, download, and details actions. History is stored in IndexedDB and grouped by date.
- Color-layer replacement and visibility controls, plus brightness, contrast, saturation, and hue post-processing that carries into exports.
- Raster exports can be rendered at 1×, 2×, 4×, or 8× resolution, subject to a 64-megapixel safety limit.
- Open a full-size SVG preview beside the SVG download; find the other export formats in their own centered section.
- Reset to defaults and drag-and-drop image input.
- Browser demo works without an app server or account. Image files are not uploaded.

## Samples and privacy

Sample files and recommended settings are in `samples/` for the local app and `site/samples/` for the browser demo. Original project artwork is CC0. The provenance and license of user-supplied samples are recorded in each directory's `manifest.json`; some entries have no license information. Browser conversion happens on-device. Third-party browser libraries and their license notices are vendored in `site/vendor/` and cached by the service worker.

## Implementation

The local Node server and hosted Pages site both serve the same browser PWA. ImageTracerJS and browser-side format libraries run on-device.
