# Implementation tracker

Last updated: 2026-12-31
Branch: `main` (scorecard work is uncommitted)
Published base: `8d9850a` (`v0.6.0`)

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
- [x] Group Color Layers, Trace resolution, Curve smoothing, and Line cleanup under an initially open General accordion that closes when another option section opens.
- [x] Define independent 0–10 success metrics for every advertised feature surface and add an AAK requirement/ticket plan with explicit exit criteria.
- [x] Pass CI and browser E2E for this source, publish tag `v0.5.1`, and verify the live app and selector.
- [ ] Redeploy and verify the Cloudflare mirror: its reachable `versions.json` reports commit `4cb97e39067e36ae2dc07f33d70b20e487fc2ae6`, while GitHub Pages reports `8d9850a329ef31393f46e313d2c4ad5b592fe534`. The configured Cloudflare API token returned HTTP 401 on a read-only deployments query.

## Repository audit

- [x] No open pull requests.
- [x] The only non-main branch was already an ancestor of `main`; removed the merged local and remote branch.
- [x] Reviewed failed release backfills: GitHub rejected uploads because releases `v0.1.0`–`v0.3.0` are immutable. Pages will build from tags instead.
- [x] Run Rust core/server/CLI/MCP tests and warnings-denied Clippy on the current source; AAK gates passed.
- [x] Add HTTP route integration tests and an end-to-end MCP stdio protocol test.
- [x] Add a `main` ruleset requiring PRs and the `rust`, `security`, and `javascript` CI checks; active ruleset ID `30981382`.
- [ ] Reconcile the active `feat/layered-color-reconstruction` remote branch and its dirty local worktree before claiming branch/release cleanup; do not delete or overwrite its in-progress implementation.
- [x] Add output geometry/fidelity contracts and stage-performance and RSS budgets for all 26 corpus samples.
- [ ] Add cross-surface settings parity, FireCraft receiver rendering acceptance, and broader persisted-history/color-edit boundary coverage.

## General options accordion (2026-12-31)

- [x] Move the four frequently used tracing controls into a compact General section and keep other option sections mutually exclusive.
- [x] Add browser regression coverage for the default-open state, all four controls, collapse-on-open, and reopening General.
- [x] Update the existing slider workflow to open General before interacting with its controls.

### Validation receipt

- `trunk build --release --public-url ./`: passed for the updated WASM app.
- `npm run test:e2e -- --reporter=line`: 4/4 passed, including the new General accordion interaction test.
- `git diff --check`: passed.
- AAK is available locally, so no project dependency was added. Its current `climb` score runs Python-specific pytest/Ruff/mypy checks and is not meaningful for this Rust/WASM + JavaScript project; `aak climb --dry-run` also crashes while formatting a pending move (`metric_after=None`). The project-native browser checks were used for this UI change.
- `docs/SUCCESS-METRICS.md` is the active 13-area scorecard. The hill climb added documentation and architecture contract checks (12/12 Node tests) and history restore assertions (4/4 browser tests); M4 and M12 meet 8/10 on current-source evidence.
- The scorecard now explicitly includes maintainability as M13. The 26-sample output-quality contract passes the recorded geometry, artifact-size, PSNR, SSIM, and localized-error thresholds.
- Current-source native validation passed: core 196 unit tests plus the 26-sample quality gate; CLI 4 tests, server 4, and MCP 5; warnings-denied Clippy for core/server/CLI/MCP. The CLI matrix covers all 13 advertised formats.
- The 26-sample release benchmark now records decode, trace, raster, output-size, and fidelity metrics. The enforced gate passed with peak RSS 62,572 KiB against a 262,144 KiB limit and per-sample stage limits of 2× baseline + 100 ms.
- Added real HTTP, CLI process, and MCP stdio contract tests. Rust execution is still unverified because the host build lease denied admission while another workspace's `cargo-llvm-cov`/`rustc` processes were active; do not raise M6–M8 based on unexecuted tests.
- `aak plan --path .` validates the 12-ticket plan. Full AAK gates remain unverified because their Rust canary was blocked by the same shared build admission pressure.
- `docs/SUCCESS-METRICS.md`, `docs/spec.md`, `docs/tickets.json`, and `aak.gates.toml` define the scorecard, requirements, backlog, and native project gates. Plan validation passed: `python3 /nas/Temp/repos/Autonomous-Agent-Kit/aak.py plan --path .`.
- The last full AAK run passed before the v0.7.0 version bump. On v0.7.0, format, native Clippy, native tests, and web tests passed; E2E stopped because `crates/web/dist` was still the v0.6.0 bundle. Trunk could not rebuild locally because its managed lease counted its own process as an active compiler. E2E therefore remains unverified on the exact source until CI builds the fresh bundle and runs it.
- `npm test`: 12/12 passed on the current source. The system-installed `/home/mkinney/.local/bin/aak` is a separate security-scanning CLI; the repository kit entrypoint is `/nas/Temp/repos/Autonomous-Agent-Kit/aak.py`.
- Active GitHub ruleset 30981382 was verified through the API. It requires PRs, `rust`/`security`/`javascript` checks, review-thread resolution, and blocks deletion/force-push; it has no bypass actors.
- Current source has not yet been committed, pushed, run through GitHub CI, released, or deployed. The Cloudflare API token still returns HTTP 401; GitHub Pages and Cloudflare continue to report different published commits.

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
- [x] Keep the release workflow's tag-based artifact build; existing immutable releases are not modified.
- [x] Add a `main` ruleset with required checks and safeguards (active ruleset 30981382).
- [ ] Add further hole/fill-rule topology fixtures and browser-side memory limits; native output corpus and stage-performance limits are covered.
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

## Comparative implementation plan (2026-12-27)

This tranche implements the concrete engineering findings from the source-level audit of other raster-to-vector projects. The current branch's `v0.5.1` release remains the rollback point.

### Phase 1 — measurable trace quality

- [x] Add a deterministic Rust quality-benchmark command over the built-in sample corpus; keep focused synthetic fixtures in the core regression suite.
- [x] Render SVG output at source dimensions and report source/output byte size, path count, PSNR, global SSIM, and localized high-error tiles for the active VTracer path.
- [x] Pin the input corpus and command in docs; record a baseline before any algorithm change.
- **Gate:** repeated runs produce the same metrics and engine selection; corrupt/unsupported images are reported without aborting the corpus.

### Phase 2 — checkerboard recovery experiment

- [x] Add an opt-in core preprocessing mode for checkerboards baked into JPEG/opaque images; leave ordinary edge-background removal unchanged.
- [x] Add generated JPEG fixtures for three grid pitch/phase combinations, enclosed checker patches, and white artwork details; add a non-grid pale-background false-positive fixture.
- [x] Surface the opt-in in the Rust web UI and the shared serialized Settings used by CLI/API/MCP.
- **Gate:** only confidently identified checkerboard pixels become transparent; false-positive fixtures remain pixel-identical; benchmark must show no material regression on the existing sample corpus.

### Phase 3 — perceptual quantizer comparison

- [x] Implement an opt-in deterministic OKLab quantizer while preserving current histogram and RGB k-means modes.
- [x] Compare all quantizers on identical corpus/settings using Phase 1 metrics and the existing photographic/JPEG samples.
- [x] Document the comparison: Histogram leads median PSNR and localized error; K-means leads median SSIM slightly; OKLab does not dominate and remains experimental.
- **Gate:** native/WASM parity, deterministic output, transparent-pixel preservation, outline and rare-color checks, and a recorded metric comparison.

### Phase 4 — installed-PWA file opening

- [x] Add image file handlers to the web manifest and consume launch files when the browser exposes the File Handling API.
- [x] Reuse the existing source-file pipeline; keep the regular picker/drop flow as the fallback.
- [x] Add browser tests for launch-file delivery, ordinary picker fallback, and no extra network upload.
- **Gate:** no worker or server dependency; launched file appears as the selected source and can be traced normally; both current and versioned release builds include the handler. Browser tests pass and live manifests return HTTP 200.

### Already satisfied / intentionally not reworked

- [x] VTracer 1.0 `Hierarchical::Cutout` maps to its shared-boundary Mosaic compositor. Existing trace seam behavior is already using the upstream shared-boundary path; do not add the other project's unwired overlap dilation.

### Current progress

- [x] Record source-level findings and the implementation gates above.
- [x] Add `crates/core/examples/quality_bench.rs`; it emits source/output bytes, path count, PSNR, global SSIM, and high-error 16×16 tile fraction. The checked-in Histogram baseline is [`quality-baseline-v0.5.1.csv`](benchmarks/quality-baseline-v0.5.1.csv), with 26/26 samples completed before the opt-in algorithm changes.
- [x] Record benchmark comparison method: use each manifest sample's settings and override only the quantizer (`histogram`, `kmeans`, or `oklab`). Resize the source with Lanczos3 to rendered SVG dimensions and composite both images over white for metrics. Tile score is a localized error signal, not semantic missing-object coverage.
- Benchmark command from the repository root: `cargo run -p img2svg-core --example quality_bench -- crates/web/samples histogram` (replace `histogram` with `kmeans` or `oklab`; append `--recover-checkerboard` to enable that experiment for the corpus). It exits nonzero if any corpus sample fails.
- Comparative medians (26 samples): Histogram 25.758 dB PSNR / 0.97040 SSIM / 1.758% high-error tiles; K-means 25.617 / 0.97294 / 2.137%; OKLab 25.584 / 0.97139 / 2.278%. Histogram leads PSNR and localized error, K-means leads SSIM slightly, and OKLab does not dominate; keep Histogram default and OKLab experimental.
- Full outputs: [`Histogram`](benchmarks/quality-histogram-v0.5.1.csv), [`K-means`](benchmarks/quality-kmeans-v0.5.1.csv), [`OKLab`](benchmarks/quality-oklab-v0.5.1.csv), and [`checkerboard recovery enabled`](benchmarks/quality-checkerboard-v0.5.1.csv).
- [x] Phase 1: two complete Histogram runs match all 26 baseline rows; corrupt-sample handling is fail-clear by construction.
- [x] Phase 2: three pitch/phase JPEG fixtures and false-positive checks pass; forcing recovery on all 26 current samples produces identical SVG sizes, path counts, and fidelity metrics.
- [x] Phase 3: three 26-sample quantizer CSVs recorded; Histogram remains default and OKLab remains experimental.
- [x] Phase 4: PWA launch/fallback browser checks pass; GitHub Pages and Cloudflare current manifests return HTTP 200; all seven versioned GitHub Pages URLs return HTTP 200.

### Release and hosting receipt

- Release `v0.6.0` is published with the web bundle and SHA-256 checksum. CI and release workflows passed.
- GitHub Pages deploy run [52161279997](https://github.com/aliasfoxkde/img2svg/actions/runs/52161279997) passed after reusing release bundles where available and building older tags that lack artifacts.
- Live current app: [GitHub Pages](https://aliasfoxkde.github.io/img2svg/) and [Cloudflare Pages](https://img2svg-aliasfoxkde.pages.dev/). Both version manifests and PWA manifests return HTTP 200.
- The version selector lists `v0.6.0`, `v0.5.1`, `v0.5.0`, `v0.4.0`, `v0.3.0`, `v0.2.0`, and `v0.1.0`; each version directory returned HTTP 200 in the live check.
- The Pages workflow prefers the exact web bundle attached to each release and builds from the tag only when no bundle exists. This avoids rebuilding published artifacts on every site deployment.

