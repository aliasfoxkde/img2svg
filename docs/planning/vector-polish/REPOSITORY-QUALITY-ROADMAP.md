# Repository quality and release plan

This is the broader quality plan requested alongside Vector Polish and sharing. It records concrete repository gaps, testable work, and tool boundaries discovered during this pass. Status is intentionally conservative: a task is complete only when its evidence is recorded.

## Current audit snapshot

- The working branch is `feat/vector-polish-and-share-workflow`. Commits `00cdd46`, `2fdebb9` and `12989c8` were pushed; the final validation additions are in progress and will be committed/pushed after their checks.
- Current user-facing app is the Rust/Leptos CSR app under `crates/web`; `site/` remains a legacy Node surface. Keep the initiative scoped to the Rust app unless a supported-surface audit proves parity is required.
- Core SVG arc parsing now converts elliptical arcs to cubic Béziers. An exact-only `vector_polish` pass is being added; it does not yet meet the requested curve fitting, region adjacency, topology measurement, or profile-specific quality criteria.
- Sharing now has a canonical lossless direct URL builder, typed direct-link size errors, SVG/CSS/HTML copy helpers, local QR generation, responsive disclosure/grid work, and native-share error handling. Browser, scanner, and FireCraft live integration evidence is still outstanding.
- `cargo test --locked -p img2svg-core -p img2svg-server`: 124 passed, 1 ignored benchmark, 0 failed. `cargo test --locked -p img2svg-web --bin img2svg-web`: 6 passed, 0 failed. `npm test`: 6 passed.
- `cargo audit`: exit 0 with one allowed unmaintained-crate warning for `paste 1.0.15` (RUSTSEC-2024-0436); full `npm audit` reports 0 vulnerabilities. `actionlint`, JavaScript syntax checks and formatting pass.
- `cargo check --locked -p img2svg-web --target wasm32-unknown-unknown` and `cargo build --locked -p img2svg-web --target wasm32-unknown-unknown --release`: both passed. Local Trunk cannot get a Cargo lease because the host wrapper classifies its own Trunk parent as an active build; this was stopped without bypassing the guard. Hosted CI will run Trunk in the normal GitHub Actions environment.
- A Playwright+axe browser suite and pinned-CI Chromium job have been added. The suite uploads the real repository `spring-bird.svg` sample, checks copy outputs and network privacy, decodes the downloaded QR PNG to its exact direct-import URL, checks 390 px bounds, captures desktop/mobile screenshots and requests WCAG 2.1 AAA axe tags. The first hosted run found AAA contrast failures in preset/trace/status/estimate/share-heading UI. CSS contrast values and light-theme hover styling were corrected; the updated run is pending.
- The `crates/web` UI no longer loads Inter or Plus Jakarta Sans from Google Fonts; it uses the platform system UI stack, removing those external requests. This change still needs visual browser review and contrast checks.
- GitForge local doctor: healthy (17 checks, 0 degraded, 3 skipped), but img2svg is not registered in its repository inventory; the CLI `repo --init` path says “API not yet wired.” No img2svg GitForge run can currently be claimed.
- The shared harness has no Aegis profile/path allowance for `/nas/Temp/repos/img2svg`. The direct Aegis gate scanned the harness repository rather than this project and is not project evidence. Do not suppress its fixture findings as img2svg findings.
- The browser suite is not yet green. The first axe run reported enhanced contrast below 7:1 for preset label/trace button/status/share group headings and ordinary contrast below 4.5:1 for estimate text/share trigger hover. The fixes removed the initial findings; the second run then exposed two remaining light-theme values (primary button 5.02:1, preset label 6.85:1). The primary override is now darkened further to exceed 7:1; another run and manual criteria review are required before AAA sign-off.
- The updated CI still triggers only on `main` pushes and pull requests, so a feature PR is required to obtain hosted CI evidence. It now tests the web package, builds release WASM and Trunk, runs Playwright+axe, fails on npm audit errors, and uses pinned Action SHAs. Release packaging now attaches a ZIP and SHA-256 file, but no tag/release has been created.
- GitHub inspection found no `main` branch protection or repository rulesets. No Actions run exists for this feature branch because the workflow triggers on `main` pushes and pull requests. Required checks and the `Safeguards` ruleset remain repository administration follow-up.
- Fresh native workspace coverage from `cargo llvm-cov --locked -p img2svg-core -p img2svg-server -p img2svg-web --all-targets --lcov` is 4,728/8,759 lines (53.98%); `vector_polish.rs` is 219/220 (99.55%), `svg.rs` 1,176/1,265 (92.96%), and `share.rs` 165/200 (82.50%). WASM-only UI paths are not included in native execution, and the workspace 99% gate remains open.

## Phase A — Finish geometry foundations

| ID | Atomic task | Acceptance evidence | State |
|---|---|---|---|
| A-01 | Audit the path tokenizer/parser for all repeated argument groups, signs, exponents, shorthand, malformed tokens, `Z`, and multiple subpaths. | Table-driven parser tests for every SVG command and malformed sequence; no silent token skipping. | Open |
| A-02 | Extend arc fixtures across both flags, rotations, radii correction, relative arcs, zero radii, equal endpoints, and degenerate endpoints. | Sampled arc-to-cubic deviation report with documented error bound; native and transformed path tests. | In progress |
| A-03 | Verify fill-rule, winding, holes, open strokes, and path attributes in both Potrace and VTracer output. | Raster round-trip fixtures for nonzero/evenodd, nested holes and open strokes; no fill-rule change. | Open |
| A-04 | Add adaptive curve flattening and symmetric contour-distance metrics with scale-aware epsilon. | Unit tests at tiny/large coordinate scales, loops, cusps, near-linear curves and degenerate segments. | Open |
| A-05 | Fix cubic-aware subpath area measurement and separate open strokes from closed filled regions. | Analytic/numerical area fixtures and hole/component preservation tests. | Open |

## Phase B — Complete Vector Polish safely

| ID | Atomic task | Acceptance evidence | State |
|---|---|---|---|
| B-01 | Run and review the exact-only `vector_polish` module tests; fix ownership/serialization edge cases. | Deterministic output, byte-for-byte Off mode, malformed-path fallback, exact geometry invariance tests. | In progress |
| B-02 | Build a licensed corpus with at least two examples per required artwork class and metadata. | Checked-in manifest includes provenance, expected features, known failure modes and generated baseline command. | Open |
| B-03 | Add repeatable raw/polished geometry metrics (nodes, paths, bytes, symmetric deviation, components, holes, intersections, time, memory). | JSON report command with golden deterministic corpus output. | Open |
| B-04 | Implement corner/cusp/inflection classification and Schneider-style adaptive cubic fitting with bounded bidirectional error. | Synthetic path tests plus per-class corpus report; protected anchors pass declared tolerance. | Open |
| B-05 | Simplify existing cubic chains and reject topology-unsafe candidates. | Cubic-heavy Potrace/VTracer fixtures show node reduction without topology or visual regressions. | Open |
| B-06 | Add speck policy, region adjacency diagnostics, and shared-boundary candidate detection. | Labelled adjacency corpus with documented false positives/negatives; diagnostics do not mutate geometry. | Open |
| B-07 | Add profile-specific options only after corpus evidence; retain Off/Original and recompute from immutable raw `base_svg`. | Persisted UI choice; preview/export match; repeated toggles are reversible and deterministic. | Open |
| B-08 | Benchmark parse, flatten, classify, fit, topology and serialization independently. | Measurements meet the roadmap latency/memory budgets or are optimized before enablement. | Open |

## Phase C — Finish Share and responsive UI

| ID | Atomic task | Acceptance evidence | State |
|---|---|---|---|
| C-01 | Verify all actions consume the exact post-edited `svg_text` value. | Browser assertions compare Preview/Download/Copy/FireCraft/QR bytes for recolored, hidden and adjusted layers. | In progress |
| C-02 | Add direct URL builder boundary tests at 499,999, 500,000 and 500,001 UTF-8 bytes, including Unicode and unsafe filenames. | Canonical URL byte identity, base64url round-trip and typed capacity failures. | Open |
| C-03 | Add FireCraft bridge boundary checks at 16 MiB minus one, exact limit and plus one; verify direct hash and v1 handshake against current FireCraft. | Real local FireCraft integration run and explicit pre-popup rejection evidence. | Open |
| C-04 | Add QR matrix decode tests at short, normal, near-capacity and over-capacity payloads. | Decoder round-trip equals the exact canonical URL; ECC M and smallest fitting version asserted. | In progress: E2E decode test added; local run pending |
| C-05 | Scan generated QR SVG and PNG with iOS and Android cameras where available. | Recorded device/browser, payload, output size and scan result; desktop decoder tests remain supplemental. | Open |
| C-06 | Complete menu/dialog accessibility: focus return, focus containment, outside-click, Escape, disabled reasons, live status, touch and 200% zoom. | Keyboard and screen-reader checklist plus automated accessibility scan; AAA contrast report in both themes. | In progress |
| C-07 | Validate responsive export grid at narrow/wide card widths, tablet/phone and 200% zoom. | Screenshots and zero overflow/clipping assertions. | In progress |

## Phase D — Coverage, strict lint and repository hygiene

| ID | Atomic task | Acceptance evidence | State |
|---|---|---|---|
| D-01 | Measure current workspace coverage with `cargo llvm-cov`; report per-crate and changed-line coverage. | Reproducible lcov/HTML artifact and baseline table. | Open |
| D-02 | Raise core/web/server test coverage to at least 99% only with meaningful behavior tests. | Coverage report reaches 99% with no excluded product logic or weakened checks. | Open |
| D-03 | Audit `cargo clippy` default and pedantic groups; enable strict lints incrementally by module. | `-D warnings` passes on all targets; any allow is narrow, documented and tested. | Open |
| D-04 | Run `cargo machete`, `cargo deny`, `cargo audit`, `npm audit`, and actionlint; remove dead dependencies and fix findings. | Zero unexplained findings; dependency policy and license report recorded. | Open |
| D-05 | Inventory generated/vendor/legacy assets and remove only files proven unused by supported build/deploy paths. | Reference scan plus size before/after table; no public surface removed without explicit rationale. | Open |
| D-06 | Audit comments, duplication, oversized modules and error handling; split pure web/share logic from `main.rs`. | Reviewable refactors with focused tests and unchanged external behavior. | Open |

## Phase E — CI/CD, security and deployment

| ID | Atomic task | Acceptance evidence | State |
|---|---|---|---|
| E-01 | Make CI run on `main` and pull requests with `--locked` Cargo commands; add web tests and release WASM build. | Required CI jobs pass on the feature PR and `main`. | Open |
| E-02 | Remove `npm audit ... || true`; keep dependency audit failures visible. | Current audit is green; future advisory fails CI with actionable output. | Open |
| E-03 | Pin third-party Actions to reviewed immutable SHAs, retain readable version comments, and enable Dependabot updates. | `actionlint` and a reviewed SHA/version inventory pass. | Open |
| E-04 | Add browser E2E, accessibility, screenshot and network/privacy checks for the CSR app. | Reproducible browser command works in CI without external artwork services. | In progress: suite and CI wiring added; first run pending |
| E-05 | Add release artifact build, checksums, provenance/attestation if supported, and release notes tied to the exact tag commit. | Draft test release has expected artifacts and verifies tag/commit identity. | Open |
| E-06 | Inspect Pages deployment settings, environments, branch protections/rulesets, artifact retention and least-privilege permissions. | GitHub API/UI evidence; `Safeguards` ruleset applied where supported without enabling paid features without approval. | Open |
| E-07 | Configure GitForge local repository/pipeline integration or document the platform prerequisite. | Actual GitForge run receipt for img2svg; health-only probes do not count. | Blocked: repo unregistered; current CLI init is a stub |
| E-08 | Add an img2svg Aegis managed profile/path allowance in the canonical harness, or obtain an equivalent supported scan route. | Aegis report for this workspace with reviewed findings and baseline. | Blocked: profile/path not allowed by harness |

## Phase F — Final acceptance and release

| ID | Atomic task | Acceptance evidence | State |
|---|---|---|---|
| F-01 | Run complete Rust, JS, WASM release, security, browser, QR and integration suites. | Exact commands, output, CI URLs and environment versions in `VALIDATION.md`. | Open |
| F-02 | Re-run AAA accessibility and visual corpus reviews; close all severe findings. | No critical regressions; signed-off matrix for theme, scale and viewport. | Open |
| F-03 | Reconcile branch with `main`, commit the final evidence and push. | Clean branch and final commit SHA recorded. | Open |
| F-04 | Open PR against `main`; do not merge. | PR includes evidence, risks, artifacts and known limitations. | Open |
| F-05 | Create the GitHub release and deploy only after the release candidate is accepted and deployment is authorized by the repository lifecycle. | Release asset checksums and Pages URL recorded; no unmerged feature build is represented as production. | Deferred until F-01–F-04 |

## Research basis

- GitHub recommends minimum `GITHUB_TOKEN` permissions and full commit-SHA pinning for third-party Actions: [workflow security hardening](https://docs.github.com/en/enterprise-cloud@latest/code-security/tutorials/secure-your-organization/protect-against-threats) and [workflow dependency lockfiles](https://docs.github.com/en/actions/concepts/security/workflow-dependency-lockfiles).
- Cargo's CI guidance recommends explicit formatting, tests, and warnings-clean linting while balancing toolchain coverage and build cost: [Cargo continuous integration](https://doc.rust-lang.org/nightly/cargo/guide/continuous-integration.html).
- WCAG 2.1 AAA Contrast (Enhanced) requires 7:1 for ordinary text and 4.5:1 for large text; this is only one success criterion, so the full accessibility audit must cover semantics, keyboard, focus, names, status, reflow and input behavior too: [WCAG 2.1](https://www.w3.org/TR/WCAG21/).
- Reference practice reviewed: Rust/Cargo CI in the [MCP Rust SDK workflow](https://github.com/modelcontextprotocol/rust-sdk/blob/main/.github/workflows/ci.yml) pins action SHAs, uses caching, and runs all-target Clippy with warnings denied. Use it as a comparison, not as an unreviewed template.
