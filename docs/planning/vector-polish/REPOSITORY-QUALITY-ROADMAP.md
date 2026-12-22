# Repository quality and release plan

This is the broader quality plan requested alongside Vector Polish and sharing. It records concrete repository gaps, testable work, and tool boundaries discovered during this pass. Status is intentionally conservative: a task is complete only when its evidence is recorded.

## Current audit snapshot

- The working branch is `feat/vector-polish-and-share-workflow`. The share/contrast and source-image clipboard/700 px normalization work is committed and pushed at `a6758cb`; PR #12 remains a draft while hosted browser validation runs.
- Current user-facing app is the Rust/Leptos CSR app under `crates/web`; `site/` remains a legacy Node surface. Keep the initiative scoped to the Rust app unless a supported-surface audit proves parity is required.
- Core SVG arc parsing now converts elliptical arcs to cubic Béziers. An exact-only `vector_polish` pass is being added; it does not yet meet the requested curve fitting, region adjacency, topology measurement, or profile-specific quality criteria.
- Sharing now has a canonical lossless direct URL builder, typed direct-link size errors, SVG/CSS/HTML copy helpers, local QR generation, responsive disclosure/grid work, and native-share error handling. Browser, scanner, and FireCraft live integration evidence is still outstanding.
- `cargo test --locked -p img2svg-core -p img2svg-server`: 128 passed, 1 ignored benchmark, 0 failed. `cargo test --locked -p img2svg-web --bin img2svg-web`: 6 passed, 0 failed. `npm test`: 6 passed.
- `cargo audit`: exit 0 with one allowed unmaintained-crate warning for `paste 1.0.15` (RUSTSEC-2024-0436); full `npm audit` reports 0 vulnerabilities. `actionlint`, JavaScript syntax checks and formatting pass.
- `cargo check --locked -p img2svg-web --target wasm32-unknown-unknown` and `cargo build --locked -p img2svg-web --target wasm32-unknown-unknown --release`: both passed. Local Trunk cannot get a Cargo lease because the host wrapper classifies its own Trunk parent as an active build; this was stopped without bypassing the guard. Hosted CI will run Trunk in the normal GitHub Actions environment.
- A Playwright+axe browser suite and pinned-CI Chromium job have been added. The suite uploads the real repository `spring-bird.svg` sample, checks copy outputs and network privacy, decodes the downloaded QR PNG to its exact direct-import URL, checks 390 px bounds, captures desktop/mobile screenshots and requests WCAG 2.1 AAA axe tags. The 4a0b2e1 hosted run passed the contrast scan but exposed an empty `aria-expanded` serialization after the Share menu opened. The binding now emits explicit string state; the next run includes source-menu clipboard checks and a second AAA scan.
- The `crates/web` UI no longer loads Inter or Plus Jakarta Sans from Google Fonts; it uses the platform system UI stack, removing those external requests. This change still needs visual browser review and contrast checks.
- Source Image now has a right-click/keyboard context menu for clipboard paste, PNG copy, original download and clear. E2E verifies PNG clipboard round-trip, original source SHA-256, menu contrast and a 1400×900 input traced to a 700×450 SVG. Hosted run `50936158924` passed security, JavaScript, format, native/web Clippy, Rust/web tests, release WASM and Trunk. E2E timed out because the detailed vector correctly exceeded QR symbol capacity. The QR E2E uses the small PNG already exercised by clipboard round-trip and decoded the PNG to the lossless FireCraft URL. Run `50939692670` found QR focus restoration happened before reactive overlay removal; QR close now keeps the Share disclosure open and restores focus after overlay removal. Run `50941765915` passed focus restoration and found a 390 px Share panel overflow (left edge x=-40.6 px); the initial mobile width rule was overridden later in the stylesheet; it now sits after every share-row rule so it takes effect. The repository SVG remains the original-download hash fixture and the separate 700 px trace remains in place.
- GitForge local doctor: healthy (17 checks, 0 degraded, 3 skipped), but img2svg is not registered in its repository inventory; the CLI `repo --init` path says “API not yet wired.” No img2svg GitForge run can currently be claimed.
- The shared harness has no Aegis profile/path allowance for `/nas/Temp/repos/img2svg`. The direct Aegis gate scanned the harness repository rather than this project and is not project evidence. Do not suppress its fixture findings as img2svg findings.
- The browser suite is not yet green. The first axe run reported enhanced contrast below 7:1 for preset label/trace button/status/share group headings and ordinary contrast below 4.5:1 for estimate text/share trigger hover. The second run cleared the prior contrast findings; the next Share disclosure assertion then exposed an empty `aria-expanded` serialization despite the menu opening. The binding now emits explicit string state; current source-menu and browser validation are pending.
- The updated CI still triggers only on `main` pushes and pull requests, so a feature PR is required to obtain hosted CI evidence. It now tests the web package, builds release WASM and Trunk, runs Playwright+axe, fails on npm audit errors, and uses pinned Action SHAs. Release packaging now attaches a ZIP and SHA-256 file, but no tag/release has been created.
- GitHub inspection found no `main` branch protection or repository rulesets. Draft PR #12 now triggers hosted Actions; its JavaScript and security jobs pass while the browser AAA gate is being repaired. Required checks and the `Safeguards` ruleset remain repository administration follow-up.
- Fresh native workspace coverage from `cargo llvm-cov --locked -p img2svg-core -p img2svg-server -p img2svg-web --all-targets --lcov --output-path target/coverage/lcov.info` is 4,889/9,652 executable lines (50.65%). `vector_polish.rs` is 220/221 (99.55%), `svg.rs` 1,194/1,287 (92.77%), `share.rs` 166/202 (82.18%), `auto.rs` 306/314 (97.45%), and `preprocess.rs` 726/746 (97.32%). WASM-only UI paths are not included in native execution; server and most web UI lines are unexercised by this native report. The workspace 99% gate remains open.
- Input normalization is being tightened to a 700 px trace maximum, source-image clipboard actions, and a more conservative automatic-background decision. The core also gets a 700 px default/clamp; this intentionally changes old saved values above 700 through the existing settings clamp.
- `Settings.simplify` now defaults to 10, with the Remove tiny details control in collapsed Optional parameters. Auto profiles and Fast/Balanced presets also use 10; Detailed stays at 1. A core regression test checks that isolated dots are filtered while the primary shape remains, with corpus/performance comparison still open.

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

## Phase G — Source image and safe input handling

| ID | Atomic task | Acceptance evidence | State |
|---|---|---|---|
| G-01 | Add a pointer and keyboard accessible Source Image context menu; clamp it to the viewport and close it with Escape/outside click. | Browser tests exercise right-click, Shift+F10/Context Menu key, Escape and axe. | In progress |
| G-02 | Paste image MIME data from the system clipboard from a direct user action; enforce current size/type rules and report denied/empty/non-image errors. | Chromium E2E with real PNG clipboard write/read plus empty and denied clipboard cases. | In progress |
| G-03 | Copy source as PNG at a 700 px maximum longest edge and keep “Download original” byte-for-byte unchanged. | Clipboard image decode/dimension assertion and original-file hash equality. | In progress |
| G-04 | Cap raster tracing and profile decode output to 700 px while preserving aspect ratio, alpha and the original input blob. | Small source remains unchanged; large source becomes exactly <=700 px on its longest edge in every trace path. | In progress |
| G-05 | Auto-enable background removal only for opaque images with a near-uniform border and >=98% matching border pixels; leave user manual override intact. | Clean-background positive fixture and textured-border/transparent-alpha negative fixtures. | In progress |
| G-06 | Audit all decode fallback paths (browser formats, Rust formats, SVG and JPEG XL) for dimension bombs and peak memory before full buffers are allocated. | Preflight bounds and adversarial tests demonstrate deterministic errors and bounded memory. | Open |
| G-07 | Verify clipboard context-menu equivalents and permission feedback on current Chromium, Firefox and Safari plus a touch-friendly path. | Browser/device matrix with permission and failure evidence. | Open |

## Phase H — Processing performance, SIMD and resilience

| ID | Atomic task | Acceptance evidence | State |
|---|---|---|---|
| H-01 | Build a versioned input corpus covering PNG/JPEG/WebP/AVIF/TIFF/GIF/SVG/JXL, alpha, flat art, gradients, photos and large dimensions. | Manifest with checksums, source/provenance, license notes, dimensions and class labels. | Open |
| H-02 | Instrument decode, profile, resize, preprocessing, trace, polish, edit and export separately; record wall time, peak RSS/JS heap, worker stalls and output geometry. | Repeatable release-mode bench output with toolchain, hardware and median/p95. | Open |
| H-03 | Define supported compressed bytes, dimensions, total decoded pixels, allocation budget and cancellation behavior; reject unsafe cases before large allocations. | Raster-bomb and extreme SVG/JXL fixtures fail with clear status and no browser crash/OOM. | Open |
| H-04 | Profile current hot loops and allocations on representative 700 px, high-color and transparent workloads before tuning. | Flamegraph/call-count plus allocation report identifies measurable bottlenecks. | Open |
| H-05 | Benchmark auto-vectorized scalar loops and stable SIMD-capable resize/pixel implementations on native and wasm32. | Keep only end-to-end gains >=15% on target workloads, with output equivalence, memory and binary-size comparisons. | Open |
| H-06 | Evaluate wasm SIMD128 build/runtime compatibility, scalar fallback, startup cost and generated code on supported browsers; do not switch the stable toolchain to nightly portable SIMD. | CI tests both paths or documents enforced runtime support; browser matrix has no unsupported-module startup failure. | Open |
| H-07 | Test repeated jobs and cancellation on low-memory mobile and desktop; release decoded buffers/workers promptly and prevent stale jobs from replacing newer results. | Soak run shows bounded memory across repeated inputs and deterministic latest-selection results. | Open |
| H-08 | Tune allocation reuse, stage concurrency and worker scheduling only where measured profiles show a win. | Before/after benchmarks meet latency/memory budgets and tests cover cancellation/races. | Open |
| H-09 | Keep “Remove tiny details” in collapsed Optional parameters with default 10; compare levels 1 and 10 on speck-heavy and thin-detail corpus fixtures. | Tests preserve primary geometry and report path/time changes; reviewed images confirm the effect on thin strokes and small holes. | In progress |

## Research basis

- GitHub recommends minimum `GITHUB_TOKEN` permissions and full commit-SHA pinning for third-party Actions: [workflow security hardening](https://docs.github.com/en/enterprise-cloud@latest/code-security/tutorials/secure-your-organization/protect-against-threats) and [workflow dependency lockfiles](https://docs.github.com/en/actions/concepts/security/workflow-dependency-lockfiles).
- Cargo's CI guidance recommends explicit formatting, tests, and warnings-clean linting while balancing toolchain coverage and build cost: [Cargo continuous integration](https://doc.rust-lang.org/nightly/cargo/guide/continuous-integration.html).
- WCAG 2.1 AAA Contrast (Enhanced) requires 7:1 for ordinary text and 4.5:1 for large text; this is only one success criterion, so the full accessibility audit must cover semantics, keyboard, focus, names, status, reflow and input behavior too: [WCAG 2.1](https://www.w3.org/TR/WCAG21/).
- System clipboard image read/write requires a secure context and explicit interaction/permission. Clipboard items have typed representations and `image/png` is the interoperable baseline; report unsupported MIME or denied-access errors: [Clipboard API](https://developer.mozilla.org/en-US/docs/Web/API/Clipboard_API), [Clipboard.read()](https://developer.mozilla.org/en-US/docs/Web/API/Clipboard/read), [ClipboardItem](https://developer.mozilla.org/en-US/docs/Web/API/ClipboardItem).
- Official Rust documentation still marks `std::simd` experimental; keep stable Rust and benchmark stable-compatible SIMD candidates such as [fast_image_resize](https://docs.rs/fast_image_resize/latest/fast_image_resize/) against scalar and existing browser resize paths. Do not add SIMD until end-to-end measurements and fallback checks pass.
- Reference practice reviewed: Rust/Cargo CI in the [MCP Rust SDK workflow](https://github.com/modelcontextprotocol/rust-sdk/blob/main/.github/workflows/ci.yml) pins action SHAs, uses caching, and runs all-target Clippy with warnings denied. Use it as a comparison, not as an unreviewed template.
