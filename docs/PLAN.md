# Quality plan

## Where the project stands

> The counts, coverage and CI notes below are historical audit snapshots, not a substitute for a fresh run. The Vector Polish roadmap task VP-000 requires the agent to capture the current branch/main SHAs, test totals, toolchain, CI state and source line counts before implementation.

- Rust workspace: `crates/core` (tracing engine, 45 tests), `crates/web` (Leptos CSR app),
  `crates/server` (axum API), `crates/jxl-decode` (on-demand JXL wasm).
- Legacy Node surface: `server.mjs`, `site/`, `engine/` with the Sharp engine and the opt-in
  wasm-vips engine; `npm run check:wasm-parity` compares both engines (18/18 images match).
- Deployment: `.github/workflows/deploy-pages.yml` (GitHub Pages) and
  `npx wrangler@4.176.0 pages deploy` (Cloudflare Pages).
- CI: `.github/workflows/ci.yml` runs rustfmt, clippy with `-D warnings`, the Rust tests and a
  JavaScript syntax check.

## Audit findings

- Fixed: 14 clippy warnings across `core` and `web`; the whole workspace is formatted.
- Aegis: mostly low-severity console-log and magic-number hits in `server.mjs` and vendored
  libvips files. Structural outliers: `crates/web/src/main.rs` was 3,615 lines in the current Vector Polish source audit (re-verify when beginning the next work session), and
  `site/vendor/wasm-vips/vips.d.ts` concentrates the repo's comments.
- `LICENSE` (MIT) is present at the repository root.
- `crates/core` has 77 passing unit tests; `crates/core/src/preprocess.rs:748` currently trips `clippy::useless-vec` on Rust 1.100.0 (tracked for the consolidation pass).
- No JavaScript unit tests; the engine parity script is the end-to-end check.
- `crates/web` has no automated tests: its logic is DOM-bound wasm.
- JPEG-compressed TIFF is not decodable; the app reports it clearly.

## Phases

### 1. Hygiene and linting (done)

- `cargo fmt` across the workspace, zero clippy warnings, CI workflow committed.

### 2. Structure and testability

- Split `crates/web/src/main.rs` into modules (`history`, `trace`, `worker`, `export`, `view`)
  so the non-DOM logic (transform parsing, mask growth, history persistence) is reachable.
- Add core tests for every path helper and edge case (empty masks, radius 0, single pixel).
- Add a JS test runner (`node --test`) for `scripts/check-wasm-parity.mjs` helpers and the
  engine selection in `engine/index.mjs`.
- Make the parity check self-hosting: start `server.mjs`, run the check, stop it, so CI can run it.

### 3. Accessibility and semantics (WCAG 2.1 AA target, AAA where feasible)

- Audit the shell: landmarks, heading order, `aria-live` on the status line, labels on every
  control, focus order and focus-visible styling.
- Verify contrast of every text/background pair in both themes; raise muted text where needed.
- Keyboard paths: drop zone, compare slider, history drawer, color rows.
- Respect `prefers-reduced-motion` (already in CSS) and test with the keyboard only.

### 4. Documentation

- README: install, build, run, test, deploy, architecture diagram, screenshots.
- `docs/architecture.md`: crates, data flow (image -> prepare -> trace -> SVG -> export).
- `.github/CONTRIBUTING.md`: build admission notes, test commands, commit style.
- Decide and add `LICENSE` (with the user).

### 5. CI/CD and release engineering

- Keep `ci.yml` green; add `cargo-deny` for licenses/advisories and `npm audit`.
- Release workflow: on `v*` tags, build the wasm bundle, attach it to the GitHub release and
  deploy Pages.
- Tag `v0.1.0` and publish release notes.

### 6. Architecture and performance

- Move the Potrace JS bridge and worker protocol into a typed module.
- Cache decode results; avoid re-decoding on settings-only changes.
- Profile a 1500 px trace and keep the worker round-trip under a second for typical images.

### 7. Security

- Triage Aegis findings (remove stray console logging in production paths, name magic numbers).
- `cargo audit`, `npm audit`, and a review of the untrusted-input surface (file parsing in
  `core`, TIFF/JPEG/GIF/AVIF/WebP decoders, the JXL wasm boundary).

### 8. Release

- Final full-suite run, deploy to both hosts, publish the GitHub release.

## Progress

- `fix/audit-edit-jxl-css`:
  - Fixed `insert_attribute` self-closing `<path .../>` bug in `crates/core/src/edit.rs` (+2 regression tests).
  - Fixed JXL cache-busting query string in `crates/web/index.html`.
  - Removed ~84.5 KB of unused Tailwind CSS and duplicate overrides from `crates/web/styles.css` (104,881 → 18,517 bytes, added `.export-scale` rule to fix `Raster scale` overlap).
  - Removed 3 unused copies of `pixelify-sans-latin.woff2` (`fonts/`, `site/fonts/`, `crates/web/fonts/`) and their copy references in `index.html` and `scripts/assemble-web-dist.sh`.
  - Added `Quantizer`, `seam_overlap` (default `0`), `alphamax`, `turnpolicy`, and `invert` to `crates/core/src/settings.rs` (+3 tests), and `minify_svg` + hidden-layer vector export tests in `crates/core/src/export.rs` (+2 tests).
  - Synced `docs/architecture.md`.
- Pending consolidation after the parallel tracing fix branch lands (`svg.rs`, `preprocess.rs`, `main.rs`):
  - Fix doubled closing quotes in `crates/core/src/svg.rs` (`replace_attribute` / `replace_fill`).
  - Wire `monochrome`, `seam_overlap`, `alphamax`, `turnpolicy`, `quantizer`, `invert`, preview view/background controls, SVG metrics readout, Copy SVG, and preview dropzone in `crates/web/src/main.rs` and `crates/core/src/preprocess.rs`.
  - Remove/archive duplicate `assets/app-BBzcQu3P.css` and legacy `site/`, `server.mjs`, `local-dashboard.html` once Rust/WASM parity is verified.
  - Fix `clippy::useless-vec` at `crates/core/src/preprocess.rs:748`.
- Gates: rustfmt clean, clippy clean with `-D warnings`, 55 Rust tests, 6 JS tests, `cargo audit`
  with zero vulnerabilities, `npm audit` (the legacy `phin` advisory needs a breaking `potrace`
  upgrade).
- Coverage of `crates/core`: 98.68% (`cargo tarpaulin`). The rest is unreachable defensive
  branches in `gradient.rs`, `preprocess.rs` and `svg.rs`.
- Accessibility audited (landmarks, labels, contrast in both themes): WCAG 2.1 AA where
  feasible; full AAA was not verified.
- GitForge was not run locally: no runner is configured on this host, so the workflows are
  validated by the real GitHub Actions runs instead.


## Vector Polish and sharing workflow (branch: `feat/vector-polish-and-share-workflow`)

The branch now contains substantial implementation and remains in draft PR #12. The application-source audit was performed at `f313fd1ab97b80844ecd5cc5c40d233764f31f6d`; subsequent commits in this pass update documentation and the PR description only. The latest code CI run passes Rust checks/builds, JS tests and security checks, but its browser/WCAG step currently fails on a stale assertion that expects a 700 px resolution maximum while the UI exposes 1,500 px. See the current audit and validation documents before relying on historical counts or status.

The implementation specification and remaining work are maintained in `docs/planning/vector-polish/`.

- [Agent handoff](planning/vector-polish/AGENT-HANDOFF.md): concise implementation instructions and preservation rules for completed work.
- [Current-state audit](planning/vector-polish/CURRENT-STATE-AUDIT-2026-12-23.md): current source findings, PR/CI status, P0 defects and priority order.
- [Output quality contract](planning/vector-polish/OUTPUT-QUALITY.md): Editable SVG, Optimized SVG and Cut/Plotter SVG behavior, color-layer grouping and paint-order rules.
- [Roadmap](planning/vector-polish/ROADMAP.md): atomic tasks, implementation gates, and follow-up tasks VP-307–VP-409.
- [Architecture](planning/vector-polish/ARCHITECTURE.md): module boundaries, geometry invariants, pipeline integration and known parser/cleanup defects.
- [Research](planning/vector-polish/RESEARCH.md): curve fitting, Potrace/VTracer, SVG path semantics, topology-preserving simplification, shared boundaries, UI and FireCraft references.
- [Validation](planning/vector-polish/VALIDATION.md): corpus requirements, geometric/topology gates, performance targets, test matrix and PR evidence template.
- [UI/share spec](planning/vector-polish/UI-SHARE-MENU.md): primary action labels/order, Share disclosure, CSS/HTML copy, QR preview/download, Web Share API, FireCraft behavior and compact responsive export grid.
- [Original planning audit](planning/vector-polish/FINAL-AUDIT.md): historical pre-implementation rationale; current findings are in the current-state audit.

Do not treat this branch as documentation-only. The share/QR/FireCraft transport and exact-only Vector Polish foundations are implemented. Curve fitting, topology-aware cleanup, editable per-color layer organization, memory preflight and performance instrumentation remain incomplete. Continue from the current audit and roadmap; do not reimplement completed work.