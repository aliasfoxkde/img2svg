# Development

## Layout

| Path | What it is |
| --- | --- |
| `crates/core` | Tracing engine: decode fallbacks, preprocessing, quantization, Potrace/VTracer, SVG editing, rasterization, export. |
| `crates/web` | Leptos CSR app (the deployed demo). |
| `crates/server` | Axum HTTP API around the engine. |
| `crates/jxl-decode` | JPEG XL decoder, built as a separate on-demand wasm module. |
| `site/`, `server.mjs`, `engine/` | Legacy Node dashboard and static JS app, kept for Sharp comparison and the opt-in wasm-vips engine. |
| `samples/` | Sample artwork and recommended settings. |
| `scripts/` | Build and bundle assembly. |
| `docs/` | Technical notes and the Wiki sources in `docs/wiki/`. |

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p img2svg-core
```

Legacy JavaScript:

```sh
node --check server.mjs site/app.js engine/*.mjs scripts/*.mjs
npm run check:engines
```

Keep `crates/core` free of DOM and browser APIs; web-specific code belongs in
`crates/web`.

## Rebuilding wasm-vips

The committed bundle in `site/vendor/wasm-vips/` is built from
[kleisauke/wasm-vips](https://github.com/kleisauke/wasm-vips) with:

```sh
DOCKER_CONTEXT=default npm run build:wasm-vips
```

Docker bind mounts resolve on the daemon host, so set `DOCKER_CONTEXT` when the
default context is remote. JXL, AVIF, and UltraHDR are disabled for build time;
SVG (resvg), PNG, JPEG, WebP, TIFF, and GIF stay enabled. See
[Engines](https://github.com/aliasfoxkde/img2svg/wiki/Engines).

## Docs and Wiki

- Technical notes live in `docs/`.
- Wiki pages are authored in `docs/wiki/`, published to the separate
  `img2svg.wiki.git` repository, and mirrored at
  [github.com/aliasfoxkde/img2svg/wiki](https://github.com/aliasfoxkde/img2svg/wiki);
  see `docs/wiki/README.md`.
- Update the README, docs, or Wiki when behavior, commands, or settings change.

## Release and deployment

- GitHub Pages: `.github/workflows/deploy-pages.yml` (Trunk build of `crates/web`).
- Cloudflare Pages: `npx wrangler@4.176.0 pages deploy <dist> --project-name img2svg-aliasfoxkde`.
- CI: `.github/workflows/ci.yml` runs formatting, Clippy with warnings denied, the Rust tests, and a JavaScript syntax check.
- Releases: `.github/workflows/release.yml`.

## Contributing

Read [CONTRIBUTING.md](https://github.com/aliasfoxkde/img2svg/blob/main/.github/CONTRIBUTING.md)
and [CODE_OF_CONDUCT.md](https://github.com/aliasfoxkde/img2svg/blob/main/.github/CODE_OF_CONDUCT.md).
Security reports go through [SECURITY.md](https://github.com/aliasfoxkde/img2svg/blob/main/.github/SECURITY.md).
