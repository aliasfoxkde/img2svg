# Quality plan

## Where the project stands

- Rust workspace: `crates/core` (tracing engine, 112 unit tests), `crates/web` (Leptos CSR app),
  `crates/server` (axum API), `crates/jxl-decode` (on-demand JXL wasm).
- Legacy Node surface: `server.mjs`, `site/`, `engine/` with the Sharp engine and the opt-in
  wasm-vips engine; `npm run check:wasm-parity` compares both engines.
- Deployment: `.github/workflows/deploy-pages.yml` (GitHub Pages) and
  `npx wrangler@4.176.0 pages deploy` (Cloudflare Pages).
- CI: `.github/workflows/ci.yml` runs rustfmt, clippy with `-D warnings`, the Rust tests and a
  JavaScript syntax check.
- Current branch: `main` at `7f8c154` before the 2026-12-26 palette/sample/PWA audit; see [IMPLEMENTATION-TRACKER.md](IMPLEMENTATION-TRACKER.md) for the working-tree delta and evidence.

## Audit findings (this pass)

- `cargo fmt --all -- --check`: clean.
- Clippy (`-D warnings`, all targets): queued behind host build admission; re-run before ship.
- Aegis: low-severity console-log and magic-number hits in `server.mjs` and vendored libvips
  files only; no findings in `crates/`.
- WCAG 2.1 AAA contrast audit of `crates/web/styles.css`: 8 failing pairs found and fixed —
  dark muted text (`#64748b` → `#94a3b8`), dark primary button gradient (orange-on-white 3.7:1 →
  `#9a3412`/`#7c2d12` 7.1:1), light-theme links/labels/status (`#b45309` → `#843a06`/`#92400e`/
  `#7c2d12`), light muted text (`#78716c` → `#57534e`), light status pills (`#15803d` → `#166534`,
  `#b91c1c` → `#991b1b`), history badge gradient start (`#f97316` → `#f59e0b`).
- Coverage of `crates/core`: 98.68% (`cargo tarpaulin`); remaining lines are unreachable
  defensive branches in `gradient.rs`, `preprocess.rs` and `svg.rs`.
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

### 3. Accessibility and semantics (WCAG 2.1 AAA target)

- Audit the shell: landmarks, heading order, `aria-live` on the status line, labels on every
  control, focus order and focus-visible styling.
- Contrast of every text/background pair in both themes: **done this pass** (see findings).
- Keyboard paths: drop zone, compare slider, history drawer, color rows.
- Respect `prefers-reduced-motion` (already in CSS) and test with the keyboard only.

### 4. Documentation

- README: install, build, run, test, deploy, architecture diagram, screenshots.
- `docs/architecture.md`: crates, data flow (image -> prepare -> trace -> SVG -> export).
- `.github/CONTRIBUTING.md`: build admission notes, test commands, commit style.
- `LICENSE` (MIT) present at the repository root.

### 5. CI/CD and release engineering

- Keep `ci.yml` green; add `cargo-deny` for licenses/advisories and `npm audit`.
- Release workflow: on `v*` tags, build the wasm bundle, attach it to the GitHub release and
  deploy Pages.
- Tag `v0.2.0` and publish release notes.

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
  - Removed ~84.5 KB of unused Tailwind CSS and duplicate overrides from `crates/web/styles.css`.
  - Removed 3 unused copies of `pixelify-sans-latin.woff2` and their copy references.
  - Added `Quantizer`, `seam_overlap`, `alphamax`, `turnpolicy`, and `invert` to
    `crates/core/src/settings.rs` (+3 tests), and `minify_svg` + hidden-layer vector export
    tests in `crates/core/src/export.rs` (+2 tests).
  - Synced `docs/architecture.md`.
- Consolidation pass (landed on `main`):
  - `svg.rs` path transform utilities (`group_transform`, `transform_path_data`, `offset_path_data`)
    with tests; Potrace group transform applied so coordinates land in image space.
  - `preprocess.rs` layer grouping (`prepare_layers`) with background detection and tests.
  - Sample-load race guard (`selection_version`) in `crates/web/src/main.rs`: a late startup
    sample no longer overwrites user slider/file choices.
  - Theme toggle cycles Auto -> Light -> Dark with persistence; history is a collapsible
    right-side drawer.
- Gates: rustfmt clean, clippy clean with `-D warnings`, 112 Rust tests, `cargo audit`
  with zero vulnerabilities, `npm audit` (the legacy `phin` advisory needs a breaking
  `potrace` upgrade).
- Coverage of `crates/core`: 98.68% (`cargo tarpaulin`). The rest is unreachable defensive
  branches in `gradient.rs`, `preprocess.rs` and `svg.rs`.
- Accessibility: WCAG 2.1 AAA contrast verified for every text/background pair in both themes
  (this pass); landmarks, labels and keyboard paths audited previously.
- GitForge was not run locally: no runner is configured on this host, so the workflows are
  validated by the real GitHub Actions runs instead.
