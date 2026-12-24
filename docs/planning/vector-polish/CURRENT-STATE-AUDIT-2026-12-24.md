# Current repository audit

**Audit date:** 2026-12-24  
**Repository:** `aliasfoxkde/img2svg`  
**Base snapshot:** `752a7b7652b4c2eddd99de7cfd857c624781269f` (`v0.4.0`)  
**Work branch:** `codex/roadmap-completion-2026-12-24`

This report replaces the status statements in the 2026-12-23 audit and the old roadmap snapshot. The 2026-12-23 file is retained as historical context. Findings below distinguish verified repository facts from work still requiring implementation or external evidence.

## Verified repository and release state

- `main` and `origin/main` were at `752a7b7652b4c2eddd99de7cfd857c624781269f`, tagged `v0.4.0`, at audit start.
- PR #12 is merged. There were no open PRs and no other remote branches in the checked repository state.
- The CI run `51503514966`, GitHub Pages run `51503515014`, and release run `51503627806` all completed successfully on the audited SHA.
- Release `v0.4.0` contains the web ZIP and SHA-256 checksum. The failed historical `v0.3.0` release still has no assets; it is not the latest release.
- GitHub Pages and Cloudflare Pages were previously observed returning HTTP 200. Only GitHub Pages had a deployment receipt tied to the audited SHA. Do not claim the Cloudflare content matches this SHA without verifying its deployed asset or build receipt.
- This shell exposes Cloudflare credential variable names, but no values were read. Read-only Pages API calls using both `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ALL_ACCESS_TOKEN` returned HTTP 401, so the current Cloudflare deployment and token validity could not be verified. No repository-level GitHub Actions secrets or variables were listed.
- The repository has no branch protection or ruleset configured for `main` (GitHub API returned no rulesets and the branch-protection endpoint returned 404). This is an operational governance gap.
- README correctly identifies the Rust/Leptos CSR app as the deployed application and `site/` as legacy. The HTTP API is self-hosted and is not provided by either Pages deployment.

## Confirmed source and documentation gaps

### Fixed in this work branch

- `RgbaImage::new` previously checked `width * height` but then calculated `pixels * 4` unchecked, and accepted dimensions which later narrow to `u32`. Constructor overflow and unsupported-dimension guards plus boundary regressions are now present in `crates/core/src/preprocess.rs`.
- `clean_paths` treated `fill="none"` stroke paths as zero-area filled geometry and could drop them when tiny-detail filtering was enabled. Stroke-only paths now bypass area pruning, with a regression in `crates/core/src/svg.rs`.
- HTTP conversions previously ran decode/trace/export synchronously inside an async handler and retained completed job payloads without a total memory cap. Decode and trace/export now run in `spawn_blocking`, at most two conversion requests are admitted concurrently, and retained job payloads are capped at 64 MiB with oldest-first eviction. Tests cover the retention policy.
- MCP had no in-source tests for initialize, tool discovery, notifications, unknown methods, invalid tool input, or malformed JSON. Focused tests now cover each of those cases.
- Release workflow now supports manual rebuild/backfill for a named tag and uploads assets idempotently. This workflow change is not live until merged; use it to backfill v0.3.0 only after it is available on the default branch.

### Still open, with source-level status checked

- Curve-aware Vector Polish is still exact-only; no adaptive curve fitting, symmetric contour-distance gate, topology-preserving optimizer, or licensed visual corpus is present.
- `keep_large_subpaths` now uses scale-aware adaptive cubic flattening and preserves explicitly stroke-only paths. It still does not model all SVG fill rules, nested holes, or filled-open-subpath semantics as a topology-aware cleanup stage.
- VTracer selects `Hierarchical::Cutout` in `crates/core/src/trace.rs`; output intent does not select Stacked versus Cutout.
- Logical editable color-layer grouping and the three independent Editable / Optimized / Cut-Plotter output contracts remain incomplete.
- Live FireCraft receiver integration and physical QR scans on iOS/Android remain external/manual acceptance work. There is no evidence in this repo proving those tests occurred.
- Browser decoding/preflight can allocate large surfaces before downsampling. Core constructor arithmetic is guarded, but browser and JXL allocation limits are not end-to-end proven.
- Stage timing, peak-memory evidence, native/browser corpus baselines, and performance budgets are not recorded for this candidate.
- Share boundary, accessibility, browser/device matrix, CLI/MCP settings parity, and server HTTP integration coverage are not complete. New MCP unit tests are not a substitute for end-to-end stdio protocol tests.
- Server job retention is now bounded and conversion work uses the blocking pool; sample manifest loading, input decode, and route response behavior still need dedicated HTTP tests. Authentication, rate limiting, and CORS policy remain intentionally unspecified, so deployments beyond localhost need an operator-owned access boundary.
- Main branch has no protection/ruleset. Configure required CI/status checks and a safeguard against force pushes/deletion as an owner-level repository setting.

## Systematic next steps and acceptance evidence

| Order | Work | Acceptance evidence | Status |
|---:|---|---|---|
| 1 | Validate current source changes and release workflow | Rust format, core/server/MCP tests, warnings-denied Clippy, actionlint; retain run output and commit SHA | In progress |
| 2 | Refresh status docs | Roadmap/handoff point to this audit; no current-state statement says PR #12 is open or v0.4.0 lacks assets | Done in this candidate; old dated report remains explicitly historical |
| 3 | Complete server async and HTTP behavior | Move decode into blocking pool; route tests cover status, payload limits, settings, job expiry/eviction and all export routes | Open |
| 4 | Complete MCP transport tests | Stdio JSON-RPC test covers initialize, notifications, list/call, parse errors, invalid image and a valid tiny image | Open |
| 5 | Harden SVG semantics and geometry | Fill/stroke/subpath classification, evenodd/nonzero holes, and raster-equivalence fixtures pass | In progress: adaptive flattening and stroke-only regression added |
| 6 | Build the quality corpus and implement optimizer | Licensed checksummed fixtures, baseline metrics, bounded symmetric error, topology/paint-order gates and reviewed before/after images | Open |
| 7 | Prove browser and memory limits | Decode preflight before large allocations, adversarial image corpus, mobile soak and median/p95 measurements | Open |
| 8 | Close sharing/UI evidence | Browser accessibility/reflow tests, QR decode boundary tests, FireCraft integration receipt, physical camera scans if available | Open / external |
| 9 | Repository settings and release hygiene | Main ruleset/protection, current release checksum verification, optionally backfill v0.3.0 after workflow merge | Owner action / pending |

## Validation limits

`cargo +1.100.1 fmt --all -- --check`, `actionlint .github/workflows/release.yml`, and `git diff --check` passed after the candidate edits. Focused package tests previously passed with 185 core, 3 server, and 3 MCP tests; package Clippy also passed with warnings denied. Two small regressions were added after those package runs (stroke-only precision and malformed MCP JSON), so a final focused rerun remains pending.

The shared host-build lease rejected immediate admission because another repository had active Cargo/Clippy processes. The managed queue also rejects this checkout because `/nas/Temp/repos/img2svg` is not in its allowed roots. Both constraints are recorded rather than bypassed. Workspace-wide validation and the new final regressions need a fresh lease admission or hosted CI evidence after a PR is opened.
