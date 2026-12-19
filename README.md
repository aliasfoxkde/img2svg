# Image to Vector

Convert raster images into editable SVG artwork. The demo is a client-side progressive web app: images are traced in your browser and are not uploaded to a server.

## Live demo

The GitHub Pages site is [Open the Image to Vector demo](https://aliasfoxkde.github.io/img2svg/). The static app is published from `site/` by GitHub Actions.

## Run locally

The local server provides the full export set, including SVG, SVGZ, PNG, JPG, WEBP, TIFF, PDF, EPS, and DXF.

```powershell
npm install
npm start
```

Open [http://localhost:3000](http://localhost:3000). Node.js 20 or newer is required.

## Deploy to GitHub Pages

The static app is in `site/`. It traces images in the browser and exports SVG, PNG, and JPG. The app shell, tracer library, and sample images are cached for repeat visits and offline use after the first successful load.

GitHub Actions publishes `site/` whenever a commit reaches `main`. Enable GitHub Pages for the repository with **Settings > Pages > Build and deployment > Source > GitHub Actions**.

To preview or publish through Cloudflare Pages instead, run `npm run pages:dev` or authenticate with `npx wrangler login` and deploy:

```sh
npm run pages:deploy
```

## Features

- Fast, balanced, and detailed presets; color depth, trace resolution, smoothing, simplification, cleanup, palette, grayscale, and edge-background controls.
- Random sample artwork with recommended settings, a before/after comparison slider, zoom, and hover detail lens.
- Open a full-size SVG preview beside the SVG download; find the other export formats in their own centered section.
- Reset to defaults and drag-and-drop image input.
- Browser demo works without an app server. Local mode adds additional export formats through the Node API.

## Samples and privacy

Sample files and recommended settings are in `samples/`. Original project artwork is CC0. The provenance and license of user-supplied samples are recorded in `samples/manifest.json`; some entries have no license information. Conversion happens locally in the browser or on the local Node process. The browser demo loads the public-domain ImageTracerJS library from jsDelivr and caches it for offline use after it has loaded successfully.

## Implementation

The local API uses Potrace for contour tracing, Sharp for image processing and raster exports, and PDFKit for PDF output. The static PWA uses ImageTracerJS for multi-color tracing in the browser. The tracing engines differ, so their results may differ slightly.
