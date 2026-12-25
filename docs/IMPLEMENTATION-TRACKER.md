# Implementation tracker

Last updated: 2026-12-25
Branch: `main`
Published base: `a40a8b30b100f23a953cf4861667e304fbd679fc`

This file is the live checklist for the current cleanup and UI work. A checked item has evidence recorded here. Unchecked work remains open; do not infer completion from a code change alone.

## Current UI fix pass

- [x] Publish a Pages release archive for every release ZIP asset and populate a version selector from the generated version manifest. Live manifest currently lists `v0.4.0` at `https://aliasfoxkde.github.io/img2svg/releases/v0.4.0/`.
- [x] Bind preview zoom directly to reactive state and apply the zoom class to the compare canvas. Fit returns to 100%.
- [x] Style Fit with the same 32px pill control, border, hover motion, and light/dark states as adjacent zoom controls; show its selected state consistently.
- [x] Give the compare canvas full width so absolutely positioned images have a real layout box.
- [x] Keep Share actions open while their controls run; outside click and Escape close the disclosure.
- [x] Make other export format buttons fill the available card width with a compact responsive grid.
- [x] Move “Remove redundant path segments” into Performance. It removes duplicate and exactly collinear segments only; curved segments, corners, fills, and holes remain protected.
- [x] Clarify Performance descriptions. “Remove tiny details” defaults to 10; “Remove specks” defaults to `< 5 px²` and refreshes the SVG used by exports.
- [x] Migrate existing version-1 local settings to version 2 and reset only those two defaults to 10 and 5. Other saved preferences are preserved.
- [x] Improve Line polish spacing: consistent summary height, explanatory copy spacing, responsive control columns, aligned labels/sliders, and reset-button spacing.
- [x] Remove the edit canvas border and shadow; add transparent/checker, light, dark, and custom background choices.
- [x] Replace gradient heading text with a solid accent color.
- [x] GitHub Actions built the CSR/WASM app and deployed commit `a40a8b30b100f23a953cf4861667e304fbd679fc`; run [51735972193](https://github.com/aliasfoxkde/img2svg/actions/runs/51735972193) succeeded.
- [ ] Run browser E2E against the current app; hosted build and direct URL checks passed, but browser automation has not been run.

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
- [ ] Web wasm build and browser checks for the current UI edits are pending.

