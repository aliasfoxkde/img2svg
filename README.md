# Image to Vector

Convert raster images into editable SVG artwork. The demo is a client-side progressive web app: images are traced in your browser and are not uploaded to a server.

## Live demo

The demo will be available at [aliasfoxkde.github.io/img2svg](https://aliasfoxkde.github.io/img2svg/) after the first successful deployment. GitHub Actions publishes the static app from `site/` when changes reach `main`.

## Run locally

The local server provides the full export set, including SVG, SVGZ, PNG, JPG, WEBP, TIFF, PDF, EPS, and DXF.

```sh
npm install
npm start
```

Open [http://localhost:3000](http://localhost:3000). Node.js 20 or newer is required.

## Deploy to GitHub Pages

The browser app lives in `site/`. It traces images in the browser and exports SVG, PNG, and JPG. After the first successful load, the app shell, tracer library, and sample images are cached for offline use.

The `Deploy GitHub Pages` workflow publishes `site/` on pushes to `main` and can also be started manually from the repository's **Actions** tab. For a fork, enable Pages in **Settings > Pages** and select **GitHub Actions** as the build and deployment source. The site URL appears in the workflow run after deployment.

To preview the static app locally, run:

```sh
npm run pages:dev
```

Cloudflare Pages deployment is also available through Wrangler. Authenticate with `npx wrangler login`, then run `npm run pages:deploy`.

## Features

- Fast, balanced, and detailed presets; color depth, trace resolution, smoothing, simplification, cleanup, palette, grayscale, and edge-background controls.
- Random sample artwork with recommended settings, a before/after comparison slider, zoom, and hover detail lens.
- Open a full-size SVG preview beside the SVG download; find the other export formats in their own centered section.
- Reset to defaults and drag-and-drop image input.
- Browser demo works without an app server. Local mode adds additional export formats through the Node API.

## Samples and privacy

Sample files and recommended settings are in `samples/` for the local app and `site/samples/` for the browser demo. Original project artwork is CC0. The provenance and license of user-supplied samples are recorded in each directory's `manifest.json`; some entries have no license information. Conversion happens locally in the browser or on the local Node process. The browser demo loads ImageTracerJS from jsDelivr and caches it for offline use after it has loaded successfully.

## Implementation

The local API uses Potrace for contour tracing, Sharp for image processing and raster exports, and PDFKit for PDF output. The static PWA uses ImageTracerJS for multi-color tracing in the browser. The tracing engines differ, so their results may differ slightly.
