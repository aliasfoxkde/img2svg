# Quality plan

## Where the project stands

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
  libvips files. Structural outliers: `crates/web/src/main.rs` is 1840 lines, and
  `site/vendor/wasm-vips/vips.d.ts` concentrates the repo's comments.
- No `LICENSE` file. Choosing one is a project decision, not a mechanical fix.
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

- All 12 tracked tasks are complete; every change is committed on `main` and deployed.
- Gates: rustfmt clean, clippy clean with `-D warnings`, 55 Rust tests, 6 JS tests, `cargo audit`
  with zero vulnerabilities, `npm audit` (the legacy `phin` advisory needs a breaking `potrace`
  upgrade).
- Coverage of `crates/core`: 98.68% (`cargo tarpaulin`). The rest is unreachable defensive
  branches in `gradient.rs`, `preprocess.rs` and `svg.rs`.
- Accessibility audited (landmarks, labels, contrast in both themes): WCAG 2.1 AA where
  feasible; full AAA was not verified.
- GitForge was not run locally: no runner is configured on this host, so the workflows are
  validated by the real GitHub Actions runs instead.
