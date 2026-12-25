# Implementation tracker

Last updated: 2026-12-25
Branch: `main`
Published base: `ead2a664173edf71bbdfeffda5b9eccf9ba04517`

This file is the live checklist for the current cleanup and UI work. A checked item has evidence recorded here. Unchecked work remains open; do not infer completion from a code change alone.

## Current audit checklist

- [ ] Restore Share as an anchored popup menu with working outside-click, Escape, copy, QR, and device-share actions.
- [ ] Show the hover magnifier as a real 3× image preview, with a label that says “3× zoom preview.”
- [ ] Match the SVG preview popup checkerboard to the small preview canvas.
- [ ] Make Fit match adjacent zoom controls and verify zoom, Fit, and scale selection in a browser.
- [ ] Enforce Performance defaults of 10 and `< 5 px²` for fresh settings, imported sample settings, and existing version-2 browser settings.
- [ ] Keep the redundant-path checkbox at 16px and align its label and description.
- [ ] Center the export scale controls below “Other export formats” and verify every listed format is supported by the Rust exporter.
- [ ] Keep current app and release builds distinct: current `v0.5.0`, archived `v0.4.0` and earlier tags.
- [ ] Add working PWA/offline support to the Rust CSR app and validate it in Chromium.
- [ ] Build each published tag directly from Git for its unique Pages URL; old GitHub releases are immutable and cannot accept backfilled ZIP assets.
- [ ] Pass CI and browser E2E for this exact source, publish tag `v0.5.0`, then verify every live version URL and the selector.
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
- [ ] Web wasm build and browser checks for the current UI edits are pending.

