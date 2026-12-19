# Image to Vector

Convert raster images into editable SVG artwork. The demo is a client-side progressive web app: images are traced in your browser and are not uploaded to a server.

## Live demo

The Cloudflare Pages project is named `img2svg`; its expected URL is [Open the Image to Vector demo](https://img2svg.pages.dev). The address becomes active after the project is imported and its first deployment completes.

## Run locally

The local server provides the full export set, including SVG, SVGZ, PNG, JPG, WEBP, TIFF, PDF, EPS, and DXF.

```powershell
npm install
npm start
```

Open [http://localhost:3000](http://localhost:3000). Node.js 20 or newer is required.

## Deploy to Cloudflare Pages

The static app is in `docs/`. It traces images in the browser and exports SVG, PNG, and JPG. The app shell, tracer library, and sample images are cached for repeat visits and offline use after the first successful load.

To import the repository in the Cloudflare dashboard, select `aliasfoxkde/img2svg`, choose **None** as the framework preset, leave the build command empty, set the build output directory to `docs`, and use project name `img2svg`.

For a local Pages preview, run `npm run pages:dev`. To publish from Wrangler, authenticate once with `npx wrangler login`, create the Pages project once, then deploy:

```sh
npx wrangler pages project create img2svg --production-branch main
npm run pages:deploy
```

After deployment, set the GitHub repository's **About > Website** field to `https://img2svg.pages.dev`.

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
