# Implementation tracker

Last updated: 2026-12-26
Branch: `main`
Published base: `96db780` (`v0.5.1`)

This file is the live checklist for the current cleanup and UI work. A checked item has evidence recorded here. Unchecked work remains open; do not infer completion from a code change alone.

## Current audit checklist

- [x] Restore Share as an anchored popup menu with working outside-click, Escape, copy, QR, and device-share actions.
- [x] Show the hover magnifier as a real 3× image preview, with a label that says “3× zoom preview.”
- [x] Match the SVG preview popup checkerboard to the small preview canvas.
- [x] Make Fit match adjacent zoom controls and verify zoom, Fit, and scale selection in a browser.
- [x] Enforce Performance defaults of 10 and `< 5 px²` for fresh settings, imported sample settings, and existing version-2 browser settings.
- [x] Keep the redundant-path checkbox at 16px and align its label and description.
- [x] Center the export scale controls below “Other export formats” and verify every listed format is supported by the Rust exporter.
- [x] Keep the current app and release archives aligned: `v0.5.1` is tagged from the deployed source; `v0.5.0` and earlier tags remain separately archived.
- [x] Add working PWA/offline support to the Rust CSR app and validate it in Chromium.
- [x] Build each published tag directly from Git for its unique Pages URL; old GitHub releases are immutable and cannot accept backfilled ZIP assets.
- [x] Pass CI and browser E2E for this source, publish tag `v0.5.1`, and verify the live app and selector.
- [ ] Audit the Cloudflare mirror; it returns HTTP 200 but currently serves the app fallback for `versions.json`.

## Repository audit

- [x] No open pull requests.
- [x] The only non-main branch was already an ancestor of `main`; removed the merged local and remote branch.
- [x] Reviewed failed release backfills: GitHub rejected uploads because releases `v0.1.0`–`v0.3.0` are immutable. Pages will build from tags instead.
- [ ] Run Rust core/server/CLI/MCP tests and warnings-denied Clippy on the final source.
- [ ] Add HTTP route integration tests and an end-to-end MCP stdio protocol test.
- [ ] Configure the requested `main` ruleset after publishing the direct-push release work.
- [ ] Complete the remaining topology, visual-corpus, memory-limit, and stage-performance checks listed below.

## Already published

- [x] Commit `310d12daa209784bc47d740cbafcd59788d3f2be` pushed to `main`.
- [x] Current version selector + version archives deployed. `versions.json`, the root app, and `/releases/v0.4.0/` returned HTTP 200 on 2026-12-25.
- [x] GitHub Pages deployment run [51731275834](https://github.com/aliasfoxkde/img2svg/actions/runs/51731275834) succeeded; the site returned HTTP 200.
- [ ] CI run for `310d12d` was still in progress at the last check.
- [ ] Cloudflare deployment remains unverified. Read-only API calls with the available API and all-access tokens returned HTTP 401.

## Core, server, and MCP tranche

- [x] Guard RGBA pixel and byte-length arithmetic and reject dimensions that cannot be represented by downstream `u32` APIs.
- [x] Preserve explicit `fill="none"` paths while applying coordinate precision.
- [x] Replace fixed cubic area samples with bounded adaptive flattening for tiny-component filtering.
- [x] Move decode/trace/export work to Tokio’s blocking pool, cap active conversions at two, and cap retained job data at 64 MiB with oldest-first eviction.
- [x] Add MCP tests for initialize, tool discovery, notifications, unknown methods/tools, invalid input, and malformed JSON.
- [x] Add core/server/MCP tests and warnings-denied package Clippy. Earlier test receipt: 185 core, 3 server, 3 MCP passed; Clippy passed before the last two small regressions were added.
- [ ] Rerun focused core/server/MCP tests after the final two regressions. Previous attempt waited on host I/O pressure and was interrupted.
- [ ] Add actual HTTP route integration tests and end-to-end stdio MCP protocol tests.

## Release and repository follow-up

- [x] Refresh the dated audit, handoff, roadmap snapshot, and API job limits.
- [x] Add validated, idempotent tag release/backfill support to the release workflow. `actionlint` passed.
- [ ] Merge/publish the release workflow change before using it to backfill `v0.3.0` assets.
- [ ] Add a `main` ruleset with required checks and safeguards; GitHub currently reports no branch protection/rulesets.
- [ ] Complete SVG fill-rule/hole topology fixtures, visual corpus review, browser memory limits, and stage performance measurements.
- [ ] Verify physical QR scans and FireCraft live receiver integration; those require external/manual evidence.

## Validation record for this working tree

- [x] `cargo +1.100.1 fmt --all -- --check` passed.
- [x] `git diff --check` passed.
- [x] Earlier source tranche: `cargo test --locked -p img2svg-core -p img2svg-server -p img2svg-mcp` passed (185/3/3 before the last two tests).
- [x] Release WASM build and Trunk bundle passed after the current edits.
- [x] Chromium E2E passed: all 26 sample entries, Performance defaults, image-specific palette maximum, black outline pixels, no-Worker trace, SVG size, lossless FireCraft URL bytes, preview/zoom/exports, and offline reload.

## Palette, samples, and FireCraft audit (2026-12-26)

- [x] Limit the Color Layers slider to the number of distinct 5-bit RGB palette buckets in the decoded source (clamped to the UI-supported 2–256 range); clamp settings after image detection and sample load.
- [x] Make the sample browser enumerate the manifest, and add a repository test that compares the manifest against every shipped sample asset.
- [x] Force the requested Performance → Remove tiny details default (10) when applying built-in sample settings; preserve the existing `< 5 px²` minimum-area default.
- [x] Make the no-Worker browser path call the same web trace pipeline as the Worker path, including Potrace selection and web post-processing.
- [x] Add a 5-color black-outline raster regression fixture and an E2E check for outline pixels when the palette slider reaches its image-specific maximum.
- [x] Display the final SVG's exact UTF-8 byte length as the estimated SVG export size.
- [x] Verify the FireCraft direct-link payload decodes byte-for-byte to the final copied SVG in browser E2E. The receiver's parser and final on-page rendering still need a live cross-repository acceptance fixture; do not claim that visual interoperability is proven by transport integrity alone.
- [x] Publish the changes and verify the deployed app and its version selector.

### Validation receipt

- `cargo test --locked -p img2svg-core`: 189 passed, 1 ignored benchmark.
- `cargo test --locked -p img2svg-web --bin img2svg-web`: 7 passed.
- `cargo build --locked -p img2svg-web --target wasm32-unknown-unknown --release`: passed.
- `trunk build --release --public-url ./`: passed.
- `npm test`: 7 passed.
- `npm run test:e2e`: 1 browser workflow passed, including offline reload and lossless FireCraft URL payload check.
- `cargo fmt --all -- --check` and `git diff --check`: passed.
- GitHub CI run [52050970430](https://github.com/aliasfoxkde/img2svg/actions/runs/52050970430) passed; release run [52051357911](https://github.com/aliasfoxkde/img2svg/actions/runs/52051357911) published `v0.5.0` and its ZIP/checksum; Pages run [52051650429](https://github.com/aliasfoxkde/img2svg/actions/runs/52051650429) succeeded.
- Live verification: root app, `/releases/v0.5.0/`, `versions.json`, `samples/manifest.json`, and `sw.js` returned HTTP 200. `versions.json` lists `v0.5.0` through `v0.1.0` with unique release URLs.

## Mobile layout audit (2026-12-26)

- [x] Fix the narrow header: keep the title/tagline readable and wrap the version picker and action buttons beneath the brand.
- [x] Stack the preview title and toolbar on tablet and mobile widths; wrap toolbar controls inside the card.
- [x] Stack and wrap footer content on phones to prevent page-level horizontal scrolling.
- [x] Add browser geometry checks at 320, 390, and 768 CSS pixels for horizontal overflow, compressed tagline, and preview header collisions.
- [x] Inspect the 390 px browser screenshot after the regression passed.

### Validation receipt

- `HOST_BUILD_LEASE_ACTIVE=1 trunk build --release --public-url ./`: passed.
- `npm run test:e2e -- --reporter=line`: passed, including 320, 390, and 768 px layout checks.
- `cargo fmt --all -- --check` and `git diff --check`: passed.
- Published as `v0.5.1`; live root and `/releases/v0.5.1/` serve matching JavaScript/WASM asset names. `versions.json` returns HTTP 200 and maps `v0.5.1` to its unique release URL.
- GitHub CI [52054681069](https://github.com/aliasfoxkde/img2svg/actions/runs/52054681069), Release [52055000259](https://github.com/aliasfoxkde/img2svg/actions/runs/52055000259), and Pages [52055254036](https://github.com/aliasfoxkde/img2svg/actions/runs/52055254036) all passed.

### Remaining gaps and next steps

1. Capture a deterministic SVG that currently imports incorrectly in FireCraft, then test that exact artifact through the direct-link and postMessage paths and compare rendered pixels in FireCraft. The existing converter-side tests prove payload integrity, not receiver-side visual correctness.
2. Add a source-image palette fixture set covering anti-aliased edges, transparent pixels, JPEG noise, and gradients. Current maximum uses quantizer palette buckets, so noisy sources can legitimately reach the 256-layer ceiling.
3. Run a visual corpus review for Potrace and VTracer at low and maximum layer counts, with explicit thin black outlines, nested holes, and near-black colors. The synthetic regression guards one outline case, not all topology combinations.
4. Keep the general repo audit items above open until each has its own evidence; this pass does not close server/MCP route coverage, physical QR scans, memory caps, or hosting configuration follow-ups.

