# Repository quality and release plan

This is the broader quality plan requested alongside Vector Polish and sharing. It records concrete repository gaps, testable work, and tool boundaries discovered during this pass. Status is intentionally conservative: a task is complete only when its evidence is recorded.

## Current audit snapshot — 2026-12-24

The authoritative repository facts and updated acceptance order are in [CURRENT-STATE-AUDIT-2026-12-24.md](CURRENT-STATE-AUDIT-2026-12-24.md). The phase tables below preserve the original task inventory; status cells that cite the 2026-12-23 branch, PR #12, or old CI run are historical and must not be read as current evidence. Refresh a task's status only with evidence for the current candidate SHA.

- Historical baseline: the 2026-12-23 branch and PR facts are superseded. PR #12 is merged; the current release and run IDs are recorded in the dated audit above.
- Current user-facing application is the Rust/Leptos CSR app under crates/web. site/ remains a legacy Node surface; do not change it unless a supported-surface audit requires parity.
- Current main.rs was 3,615 lines in the audited source snapshot. Extract only independently testable logic as part of scoped tasks; do not use this initiative as a broad UI rewrite.
- Current tracing defaults: 700 px resolution, manual maximum 1,500 px, 8-color palette, simplify/speck filter 10, seam_overlap 0 in Settings::default, minimum area 5. Auto profile suggestions remain roughly 500–700 px; profile-specific Potrace overlap may use 1 px.
- SVG A/a elliptical arc conversion is implemented in core/svg.rs. Expand differential tests; do not reimplement.
- Vector Polish is implemented only as an Off/Conservative exact-segment pass. Curve fitting, cubic-chain reduction, topology metrics, shared-boundary reconstruction and licensed corpus comparison remain incomplete.
- Sharing implementation includes local QR generation, Copy SVG/CSS/HTML, a canonical exact-byte FireCraft direct URL, a direct URL threshold of 500,000 SVG bytes, and a version-1 opener/message bridge up to FireCraft's 16 MiB ceiling. QR and URL Share require a direct URL; they do not carry the bridge payload.
- The FireCraft message bridge boundary test exists; live FireCraft integration remains open. QR matrix/PNG decode E2E exists; physical iOS/Android camera scans remain open.
- The previous 50.72% native line-coverage measurement and the older 50944720371 / 50947967139 CI runs are historical checkpoints, not current-head evidence. Re-measure coverage at the candidate SHA.
- Historical source defects: post-process rounding and Quantizer wiring were fixed after this snapshot. Remaining source findings are listed in the dated audit above; re-check each before changing code.
- Production deployment references in older snapshots describe a bcb64b0 Pages deployment. Do not present the feature branch as deployed or production-ready without a current deployment receipt.

The detailed source findings, priorities and constraints are in [CURRENT-STATE-AUDIT-2026-12-23.md](CURRENT-STATE-AUDIT-2026-12-23.md). The output structure and profile contracts are in [OUTPUT-QUALITY.md](OUTPUT-QUALITY.md).

## Phase A — Finish geometry foundations

| ID | Atomic task | Acceptance evidence | State |
|---|---|---|---|
| A-01 | Audit the path tokenizer/parser for all repeated argument groups, signs, exponents, shorthand, malformed tokens, `Z`, and multiple subpaths. | Table-driven parser tests for every SVG command and malformed sequence; no silent token skipping. | Open |
| A-02 | Extend arc fixtures across both flags, rotations, radii correction, relative arcs, zero radii, equal endpoints, and degenerate endpoints. | Sampled arc-to-cubic deviation report with documented error bound; native and transformed path tests. | Implementation present; edge corpus open |
| A-03 | Verify fill-rule, winding, holes, open strokes, and path attributes in both Potrace and VTracer output. | Raster round-trip fixtures for nonzero/evenodd, nested holes and open strokes; no fill-rule change. | Open |
| A-04 | Add adaptive curve flattening and symmetric contour-distance metrics with scale-aware epsilon. | Unit tests at tiny/large coordinate scales, loops, cusps, near-linear curves and degenerate segments. | In progress: adaptive cubic flattening added for area measurement; contour-distance metrics remain open |
| A-05 | Fix cubic-aware subpath area measurement and separate open strokes from closed filled regions. | Analytic/numerical area fixtures and hole/component preservation tests. | In progress: adaptive curve area sampling and explicit `fill="none"` preservation added; fill-rule/hole classification remains open |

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
| C-02 | Add direct URL builder boundary tests at 499,999, 500,000 and 500,001 UTF-8 bytes, including Unicode and unsafe filenames. | Canonical URL byte identity, base64url round-trip and typed capacity failures. | Done |
| C-03 | Add FireCraft bridge boundary checks at 16 MiB minus one, exact limit and plus one; verify direct hash and v1 handshake against current FireCraft. | Real local FireCraft integration run and explicit pre-popup rejection evidence. | In progress: 16 MiB boundary tests pass locally and in hosted CI; live integration remains open |
| C-04 | Add QR matrix decode tests at short, normal, near-capacity and over-capacity payloads. | Decoder round-trip equals the exact canonical URL; ECC M and smallest fitting version asserted. | In progress: E2E decode test added; local run pending |
| C-05 | Scan generated QR SVG and PNG with iOS and Android cameras where available. | Recorded device/browser, payload, output size and scan result; desktop decoder tests remain supplemental. | Open |
| C-06 | Complete menu/dialog accessibility: focus return, focus containment, outside-click, Escape, disabled reasons, live status, touch and 200% zoom. | Keyboard and screen-reader checklist plus automated accessibility scan; AAA contrast report in both themes. | In progress |
| C-07 | Validate responsive export grid at narrow/wide card widths, tablet/phone and 200% zoom. | Screenshots and zero overflow/clipping assertions. | In progress |

## Phase D — Coverage, strict lint and repository hygiene

| ID | Atomic task | Acceptance evidence | State |
|---|---|---|---|
| D-01 | Measure current workspace coverage with `cargo llvm-cov`; report per-crate and changed-line coverage. | Reproducible lcov/HTML artifact and baseline table. | In progress: fresh LCOV and line summary measured; 99% gate open |
| D-02 | Raise core/web/server test coverage to at least 99% only with meaningful behavior tests. | Coverage report reaches 99% with no excluded product logic or weakened checks. | Open |
| D-03 | Audit `cargo clippy` default and pedantic groups; enable strict lints incrementally by module. | `-D warnings` passes on all targets; any allow is narrow, documented and tested. | Open |
| D-04 | Run `cargo machete`, `cargo deny`, `cargo audit`, `npm audit`, and actionlint; remove dead dependencies and fix findings. | Zero unexplained findings; dependency policy and license report recorded. | Open |
| D-05 | Inventory generated/vendor/legacy assets and remove only files proven unused by supported build/deploy paths. | Reference scan plus size before/after table; no public surface removed without explicit rationale. | Open |
| D-06 | Audit comments, duplication, oversized modules and error handling; split pure web/share logic from `main.rs`. | Reviewable refactors with focused tests and unchanged external behavior. | Open |

## Phase E — CI/CD, security and deployment

| ID | Atomic task | Acceptance evidence | State |
|---|---|---|---|
| E-01 | Make CI run on `main` and pull requests with `--locked` Cargo commands; add web tests and release WASM build. | Required CI jobs pass on the feature PR and `main`. | Main CI passed at `752a7b7` (run 51503514966); current candidate not in hosted CI yet |
| E-02 | Remove `npm audit ... || true`; keep dependency audit failures visible. | Current audit is green; future advisory fails CI with actionable output. | Open |
| E-03 | Pin third-party Actions to reviewed immutable SHAs, retain readable version comments, and enable Dependabot updates. | `actionlint` and a reviewed SHA/version inventory pass. | Open |
| E-04 | Add browser E2E, accessibility, screenshot and network/privacy checks for the CSR app. | Reproducible browser command works in CI without external artwork services. | Main CI passed at `752a7b7` (run 51503514966) |
| E-05 | Add release artifact build, checksums, provenance/attestation if supported, and release notes tied to the exact tag commit. | Draft test release has expected artifacts and verifies tag/commit identity. | v0.4.0 ZIP/checksum published (run 51503627806); provenance/attestation not verified |
| E-06 | Inspect Pages deployment settings, environments, branch protections/rulesets, artifact retention and least-privilege permissions. | GitHub API/UI evidence; `Safeguards` ruleset applied where supported without enabling paid features without approval. | Open |
| E-07 | Configure GitForge local repository/pipeline integration or document the platform prerequisite. | Actual GitForge run receipt for img2svg; health-only probes do not count. | Blocked: repo unregistered; current CLI init is a stub |
| E-08 | Add an img2svg Aegis managed profile/path allowance in the canonical harness, or obtain an equivalent supported scan route. | Aegis report for this workspace with reviewed findings and baseline. | Blocked: profile/path not allowed by harness |

## Phase F — Final acceptance and release

| ID | Atomic task | Acceptance evidence | State |
|---|---|---|---|
| F-01 | Run complete Rust, JS, WASM release, security, browser, QR and integration suites. | Exact commands, output, CI URLs and environment versions in `VALIDATION.md`. | Open |
| F-02 | Re-run AAA accessibility and visual corpus reviews; close all severe findings. | No critical regressions; signed-off matrix for theme, scale and viewport. | Open |
| F-03 | Reconcile branch with `main`, commit the final evidence and push. | Clean branch and final commit SHA recorded. | In progress: branch is up to date with main; further initiative gates remain |
| F-04 | Open PR against `main`; do not merge. | PR includes evidence, risks, artifacts and known limitations. | Historical: PR #12 merged; this candidate has no PR yet |
| F-05 | Create the GitHub release and deploy only after the release candidate is accepted and deployment is authorized by the repository lifecycle. | Release asset checksums and Pages URL recorded; no unmerged feature build is represented as production. | v0.4.0 release and GitHub Pages deploy succeeded; Cloudflare SHA receipt unverified |

## Phase G — Source image and safe input handling

| ID | Atomic task | Acceptance evidence | State |
|---|---|---|---|
| G-01 | Add a pointer and keyboard accessible Source Image context menu; clamp it to the viewport and close it with Escape/outside click. | Browser tests exercise right-click, Shift+F10/Context Menu key, Escape and axe. | In progress |
| G-02 | Paste image MIME data from the system clipboard from a direct user action; enforce current size/type rules and report denied/empty/non-image errors. | Chromium E2E with real PNG clipboard write/read plus empty and denied clipboard cases. | In progress |
| G-03 | Copy source as PNG at a 700 px maximum longest edge and keep “Download original” byte-for-byte unchanged. | Clipboard image decode/dimension assertion and original-file hash equality. | In progress |
| G-04 | Keep the default trace working size at 700 px while exposing the current 1,500 px manual maximum; preserve aspect ratio, alpha and the original input blob. | Slider maximum is 1,500 px, default is 700 px, and each selected resolution produces matching viewBox dimensions in browser/Rust/JXL paths. | Main hosted browser suite passed at `752a7b7`; cross-path dimensions still need a complete evidence matrix |
| G-05 | Auto-enable background removal only for opaque images with a near-uniform border and >=98% matching border pixels; leave user manual override intact. | Clean-background positive fixture and textured-border/transparent-alpha negative fixtures. | Done |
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


## Phase I — Editable SVG output and gap quality (P0/P1)

| ID | Atomic task | Acceptance evidence | State |
|---|---|---|---|
| I-01 | Fix whole-unit rounding in post_process_paths when either smoothing or simplification is enabled. | Fractional cubic/path fixtures prove unaffected coordinates retain intended precision and raster diff remains within tolerance. | Open |
| I-02 | Replace endpoint-only cubic subpath area measurement; explicitly classify fill versus stroke and subpath closure. | Curved small components, holes, open filled subpaths and stroke-only fixtures pass with correct filtering. | In progress: adaptive flattening and explicit stroke-only preservation added; full SVG fill semantics remain open |
| I-03 | Reproduce and classify gaps for Potrace, VTracer Cutout, VTracer Stacked, smoothing, transparency, quantization and preview scaling. | Minimal and realistic gap corpus with raw/post-process/render comparison and labelled root cause. | Open |
| I-04 | Make the Quantizer control functional or remove/disable the unused Kmeans option. | Tests prove distinct documented algorithms through both prepare() and prepare_layers(), or unavailable option is removed. | Open |
| I-05 | Add VTracer Stacked/Cutout output intent and select profile defaults from same-fixture comparisons. | Editability, visual, topology, path-size and plotter tests distinguish both modes. | Open |
| I-06 | Implement logical color-layer membership, stable IDs and path grouping without unsafe paint-order changes. | Interleaved overlapping-color fixtures render identically; each path remains separately editable by default. | Open |
| I-07 | Implement Editable SVG, Optimized SVG and Cut/Plotter SVG output profiles. | Each profile has a documented contract and independent corpus/round-trip tests. | Open |
| I-08 | Implement adaptive cubic fitting and existing-cubic chain simplification after geometric/topology foundations pass. | Bidirectional error, protected anchors, holes/components and shared boundaries remain within declared tolerance. | Open |
| I-09 | Add same-color path merge only as an explicit compatibility-gated operation, not a default layer conversion. | Overlap, fill-rule, opacity, stroke and interleaved paint-order tests prove when merge is safe. | Open |

## Phase J — Large-file sharing and resource/performance safety (P1)

| ID | Atomic task | Acceptance evidence | State |
|---|---|---|---|
| J-01 | Add native SVG File sharing for direct URLs above 500 KB where navigator.canShare({files}) succeeds. | Device/browser tests prove exact SVG file content, MIME, name and truthful unsupported/cancel/failure behavior. | Open |
| J-02 | Evaluate a same-origin IndexedDB one-time FireCraft handoff with a coordinated receiver-side change. | Cross-page same-origin integration, TTL, single-use, cancellation, size limits and cleanup tests. | Proposal; FireCraft work required |
| J-03 | Define and enforce decoded pixel/memory limits before large RGBA allocation. | Dimension bombs, decompression-heavy rasters and malformed JXL fail/downsample deterministically without browser OOM. | Open |
| J-04 | Add checked arithmetic to image dimensions and buffer-size calculations. | Boundary tests prove overflow cannot wrap into undersized allocations. | Open |
| J-05 | Instrument each conversion stage and establish native/browser baseline median/p95 and memory. | Reproducible stage report with toolchain, browser, source fixtures and output complexity. | Open |
| J-06 | Cache geometry-derived SVG across color-only edits and profile measured allocation/copy hotspots. | Browser performance evidence and output equivalence tests show no redundant geometry reruns. | Open |
| J-07 | Benchmark morphology, release optimization levels and SIMD candidates only after profiling. | End-to-end timing, peak memory, bundle size and scalar fallback/compatibility evidence. | Open |
| J-08 | Add a measured Performance section that explains Fast/Balanced/Detailed controls and current dimensions. | Presets have tested settings; displayed metrics reflect actual run measurements, not estimates presented as facts. | Open |

## Research basis

- GitHub recommends minimum `GITHUB_TOKEN` permissions and full commit-SHA pinning for third-party Actions: [workflow security hardening](https://docs.github.com/en/enterprise-cloud@latest/code-security/tutorials/secure-your-organization/protect-against-threats) and [workflow dependency lockfiles](https://docs.github.com/en/actions/concepts/security/workflow-dependency-lockfiles).
- Cargo's CI guidance recommends explicit formatting, tests, and warnings-clean linting while balancing toolchain coverage and build cost: [Cargo continuous integration](https://doc.rust-lang.org/nightly/cargo/guide/continuous-integration.html).
- WCAG 2.1 AAA Contrast (Enhanced) requires 7:1 for ordinary text and 4.5:1 for large text; this is only one success criterion, so the full accessibility audit must cover semantics, keyboard, focus, names, status, reflow and input behavior too: [WCAG 2.1](https://www.w3.org/TR/WCAG21/).
- System clipboard image read/write requires a secure context and explicit interaction/permission. Clipboard items have typed representations and `image/png` is the interoperable baseline; report unsupported MIME or denied-access errors: [Clipboard API](https://developer.mozilla.org/en-US/docs/Web/API/Clipboard_API), [Clipboard.read()](https://developer.mozilla.org/en-US/docs/Web/API/Clipboard/read), [ClipboardItem](https://developer.mozilla.org/en-US/docs/Web/API/ClipboardItem).
- Official Rust documentation still marks `std::simd` experimental; keep stable Rust and benchmark stable-compatible SIMD candidates such as [fast_image_resize](https://docs.rs/fast_image_resize/latest/fast_image_resize/) against scalar and existing browser resize paths. Do not add SIMD until end-to-end measurements and fallback checks pass.
- Reference practice reviewed: Rust/Cargo CI in the [MCP Rust SDK workflow](https://github.com/modelcontextprotocol/rust-sdk/blob/main/.github/workflows/ci.yml) pins action SHAs, uses caching, and runs all-target Clippy with warnings denied. Use it as a comparison, not as an unreviewed template.
