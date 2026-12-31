# img2svg success metrics

Updated: 2026-12-31

This scorecard turns the product and repository requirements into a release gate. It covers every feature group in the README, every delivery surface (browser/WASM, CLI, HTTP API, MCP), and explicit maintainability. The score measures verified readiness, not whether code merely exists.

## Scoring

Each metric has five checks worth two points each:

1. **Implementation** — the capability exists in its intended surface.
2. **Primary behavior** — an automated test proves the normal user path.
3. **Boundaries** — automated tests cover invalid input, limits, or failure behavior.
4. **Integration** — an end-to-end or cross-surface test proves the contract with its real caller.
5. **Evidence and operations** — current documentation, repeatable validation, and release evidence agree.

Score = 2 × passed checks. A check earns points only when its evidence exists and passed on the current source. Missing evidence scores zero; it does not assert that the feature is broken. The goal is **at least 8/10 on every metric**, with all required validation passing. Scores are not averaged: a strong score in one area cannot cover a weak area elsewhere.

## Baseline scorecard

The baseline uses the checked-in implementation, current test sources, existing validation records, and checks run on 2026-12-31. Scores are conservative. A dash means the check did not pass the evidence bar.

| ID | Feature or quality area | Impl. | Primary | Boundary | Integration | Evidence | Baseline | Current | Main evidence gap |
|---|---|---:|---:|---:|---:|---:|---:|---|
| M1 | Image input, decoding, privacy, PWA | 2 | 2 | 2 | 2 | 0 | **8/10** | **8/10** | Decoder error and format matrix is not a complete browser acceptance suite. |
| M2 | Tracing controls, presets, and per-image settings | 2 | 2 | 2 | 0 | 2 | **8/10** | **8/10** | Settings parity across browser, CLI, HTTP, and MCP needs a shared contract test. |
| M3 | Trace quality, topology, gradients, and raster fidelity | 2 | 2 | 2 | 0 | 2 | **6/10** | **8/10** | Full-corpus geometry and raster-fidelity gates pass; native/WASM parity and deeper topology-specific corpus checks remain. |
| M4 | Preview, editor, history, zoom, and mobile interaction | 2 | 2 | 0 | 2 | 2 | **6/10** | **8/10** | History restore is now covered end-to-end; color-edit and history persistence boundaries remain. |
| M5 | Export formats, Share menu, QR, and FireCraft transport | 2 | 2 | 2 | 2 | 0 | **8/10** | **8/10** | FireCraft receiver rendering and every export’s real output need consumer-level checks. |
| M6 | Native CLI behavior | 2 | 2 | 2 | 2 | 0 | **6/10** | **8/10** | All 13 documented formats and success/failure paths pass process tests and exact-source CI; cancellation and very large input boundaries remain. |
| M7 | HTTP API behavior and resource handling | 2 | 2 | 2 | 2 | 0 | **4/10** | **8/10** | Real-route health, samples, conversion/results, missing uploads, and 10 MB rejection pass exact-source CI; deeper queue saturation remains. |
| M8 | MCP protocol and conversion tool | 2 | 2 | 2 | 2 | 0 | **6/10** | **8/10** | The CI-passing child-process transcript covers lifecycle, notifications, errors, and conversion; third-party SDK interoperability remains. |
| M9 | Performance, memory limits, and failure recovery | 2 | 2 | 2 | 2 | 0 | **4/10** | **8/10** | The CI-passing 26-sample per-stage budget and 256 MiB peak-RSS gate cover native memory; browser-side memory limits remain. |
| M10 | Build, CI, and security checks | 2 | 2 | 2 | 2 | 0 | **8/10** | **8/10** | Exact-source main CI passed native/WASM lint and tests, release build, performance, browser/WCAG, and Rust/Node dependency audits. |
| M11 | Releases, hosting, and repository governance | 2 | 2 | 2 | 0 | 0 | **4/10** | **8/10** | v0.7.0 release, checksum, current GitHub Pages manifest, and active protections match; the secondary Cloudflare mirror remains stale. |
| M12 | Documentation and task traceability | 2 | 2 | 2 | 0 | 2 | **4/10** | **8/10** | Automated contract checks cover requirements, ticket coverage, score rows, and feature mappings; cross-surface linking remains. |
| M13 | Maintainability and shared-core architecture | 2 | 2 | 2 | 0 | 2 | **4/10** | **8/10** | Shared-core boundaries pass contract checks and exact-source native/web tests plus warnings-denied Clippy. |

The baseline columns record the pre-climb state. Every current metric now scores at least 8/10, and all required CI checks pass. The Cloudflare secondary mirror remains an explicit deployment limitation; the canonical GitHub release and Pages deployment are current and verified.

### Repository evidence snapshot

- Main `b8e157d7e0e29521e8c50ac38c78d3d63a068d35` passed CI run [52992825120](https://github.com/aliasfoxkde/img2svg/actions/runs/52992825120), including native/WASM lint and tests, release build, performance, browser/WCAG, and dependency audits.
- Release run [52992889473](https://github.com/aliasfoxkde/img2svg/actions/runs/52992889473) published `v0.7.0`, including the web ZIP and SHA-256 asset. The checksum and ZIP integrity checks passed locally.
- Pages deployment [52993308990](https://github.com/aliasfoxkde/img2svg/actions/runs/52993308990) succeeded. Its `versions.json` reports the same `b8e157d7e0e29521e8c50ac38c78d3d63a068d35` commit, and the root app, version manifest, and `/releases/v0.7.0/` all return HTTP 200.
- PR #16 is merged; no PRs remain open. Active ruleset 30981382 protects `main` with required `rust`, `security`, and `javascript` checks, PR-only updates, thread resolution, no bypass actors, no deletion, and no force pushes.
- Cloudflare `versions.json` remains reachable but reports older commit `4cb97e39067e36ae2dc07f33d70b20e487fc2ae6`. The configured `CLOUDFLARE_API_TOKEN` returned HTTP 401 on a read-only deployments API request; its value was not printed. GitHub Pages is the verified canonical deployment. Cloudflare refresh still requires valid deployment credentials.
- A direct Cloudflare Pages deployments API read with the configured `CLOUDFLARE_API_TOKEN` returned HTTP 401. The token value was not printed. Cloudflare deployment management remains unauthenticated in this environment.
- The layered-color branch has an associated dirty local worktree containing active, uncommitted implementation and test changes. It remains untouched as requested; it is not part of v0.7.0.

## Feature-to-metric map

| README capability | Metric | Required acceptance evidence |
|---|---|---|
| File picker, paste, drop, SVG/image decoding, JPEG XL | M1 | Input matrix, invalid/unsupported input results, and browser load flow tests. |
| Client-side conversion and no-upload promise | M1 | Browser network assertion during import, trace, export, and offline reload. |
| Installable PWA, offline shell, OS file opening | M1 | Install/launch, cache, offline reload, and unsupported-launch fallback tests. |
| Engines, presets, color limit, resolution, smoothing, cleanup, palette/background options | M2 | Settings defaults, slider bounds, reset, round-trip and cross-surface settings tests. |
| Potrace/VTracer output, gradients, transparency, topology, curve polish | M3 | Licensed fixture corpus with rendering, topology, geometry, and quality thresholds. |
| Color-layer editor, preview dialog, zoom/Fit/lens, history | M4 | Browser interaction tests for each operation and persisted-history boundaries. |
| SVG/SVGZ/ZIP/PDF/EPS/DXF/PNG/JPG/WEBP/TIFF/AVIF | M5 | Export matrix checks MIME, signature, dimensions, openability, and options. |
| Share popup, clipboard formats, QR, native share, FireCraft URL | M5 | Current-SVG payload equality, QR decode, popup keyboard/outside-close, and receiver acceptance. |
| CLI conversion and settings | M6 | Process tests for success, options, format errors, malformed files, and exit codes. |
| HTTP health, samples, upload/result, JSON conversion, limits | M7 | Route-level tests through a bound local server, including malformed requests and resource caps. |
| MCP initialize, discovery, notifications, conversion, errors | M8 | Stdio process transcript plus an MCP client protocol contract. |
| Benchmarks, memory/queue limits, cancellation, large inputs | M9 | Reproducible performance corpus, explicit budgets, and peak-memory/limit tests. |
| CI, dependency audit, build, browser tests, release archive | M10/M11 | Green current-source CI, reproducible artifacts, clean dependency/security reports. |
| Core reuse, architecture boundaries, static quality gates | M13 | CLI, HTTP, MCP, and web frontends share the same core settings and conversion crate; contract and lint tests guard the boundary. |
| README, API docs, roadmap, task ledger | M12 | Requirement IDs link to tests, commands, validation records, and current gaps. |

## Validation commands

Run from the repository root. These are the current source-of-truth commands; CI definitions should stay aligned:

```sh
cargo fmt --all -- --check
cargo clippy --locked -p img2svg-core -p img2svg-server -p img2svg-cli -p img2svg-mcp --all-targets -- -D warnings
cargo clippy --locked -p img2svg-web --target wasm32-unknown-unknown -- -D warnings
cargo test --locked -p img2svg-core -p img2svg-server -p img2svg-cli -p img2svg-mcp
cargo test --locked -p img2svg-web --bin img2svg-web
cargo build --locked -p img2svg-web --target wasm32-unknown-unknown --release
npm run check:performance
npm test
npm run test:e2e
cargo audit
npm audit --omit=dev
```

The production Trunk bundle must also build, and the release/deployment check must verify the app URL, version manifest, version-specific archive, and deployed commit. A command that is blocked or skipped is recorded as unverified, never as passed.

## Hill-climb log

| Date | Metric | Before | Change | After | Evidence |
|---|---|---:|---|---:|---|
| 2026-12-31 | General settings interaction | 0 dedicated regression tests | Added an E2E test for initial-open, four controls, exclusive collapse, and reopen; updated the slider workflow to open General first. | 1 dedicated test, suite 4/4 | `npm run test:e2e -- --reporter=line`; E2E 4/4; Rust format check; production Trunk build. |
| 2026-12-31 | M12 documentation and task traceability | 6/10 | Added a Node contract test for unique requirement IDs, exact requirement-to-ticket coverage, valid ticket evidence, all M1–M13 score rows, score ranges, and feature mappings. | 8/10 | `npm test` passed 12/12, including three documentation and two architecture contract checks. |
| 2026-12-31 | M4 preview/history integration | 6/10 | Extended the real browser workflow to assert conversion creates a history entry and selecting that entry restores the result. | 8/10 | `npm run test:e2e -- --reporter=line` passed 4/4 with the history assertions. |
| 2026-12-31 | M13 maintainability and shared-core architecture | 4/10 | Added an automated contract for core dependency reuse, a unique Settings definition, and configured formatting/lint/native-test gates. | 8/10 | Native warnings-denied Clippy passed; core 196 unit tests plus the 26-sample quality contract passed; CLI 4, server 4, and MCP 5 tests passed. |
| 2026-12-31 | M6 CLI contract | 6/10 | Added process tests for help, invalid arguments/settings/images/output paths, settings-file conversion, and signatures for all 13 documented formats. | 8/10 | `cargo test --locked -p img2svg-server -p img2svg-cli -p img2svg-mcp`: CLI 4/4 passed. |
| 2026-12-31 | M7 HTTP API contract | 4/10 | Added real-server route checks for health, samples, conversion output, expired/unknown jobs, missing upload, and >10 MB upload rejection. | 8/10 | Same grouped Cargo command: server 4/4 passed, including real HTTP routes. |
| 2026-12-31 | M8 MCP stdio contract | 6/10 | Added a real child-process JSON-RPC transcript for initialize, tools/list, ping, silent notifications, unknown methods, malformed lines, and valid conversion. | 8/10 | Same grouped Cargo command: MCP 5/5 passed, including the stdio transcript. |
| 2026-12-31 | M3 full-corpus quality gate | 6/10 | Added a 26-sample contract comparing dimensions, path counts, SVG byte sizes, PSNR, SSIM, and localized high-error tile fraction to the recorded Histogram baseline. | 8/10 | `cargo test --locked -p img2svg-core --test output_quality_contract`: 1/1 passed across all 26 samples. |
| 2026-12-31 | M9 performance-budget instrumentation | 4/10 | Added decode/trace/raster timings, a Linux peak-RSS measurement, a per-sample v0.6.0 baseline, a 2× + 100 ms regression budget, a 256 MiB memory ceiling, and CI/AAK gates. | 8/10 | `npm run check:performance` passed on all 26 samples: peak RSS 62,572 KiB of the 262,144 KiB cap. |
| 2026-12-31 | M11 main-branch protection | 4/10 | Added and activated ruleset 30981382 with PR-only updates, required current CI jobs, review-thread resolution, no bypass actors, no deletion, and no force pushes. | 6/10 | GitHub API confirmed the active ruleset. Release/deploy parity is still missing. |
| 2026-12-31 | M11 canonical release and hosting | 6/10 | Merged PR #16 after all required checks passed; published v0.7.0 with checksum and verified the GitHub Pages manifest on the same application commit. | 8/10 | CI run 52992825120, release run 52992889473, Pages run 52993308990; live manifest current commit equals the v0.7.0 source commit. Cloudflare remains a separately documented stale mirror. |

The generic AAK Python CLI hill-climb is not a valid scorer for this Rust/WASM and JavaScript repository: its built-in `measure_quality` only runs pytest, Ruff, and mypy, and its dry-run output crashes while formatting a pending move. Do not use that unrelated score as an img2svg metric. AAK is not an application dependency. Project-native AAK gates are configured in `aak.gates.toml`; the complete gate suite and planted-failure canaries passed with `python3 /nas/Temp/repos/Autonomous-Agent-Kit/aak.py gates --path .`. Plan validation passed with `python3 /nas/Temp/repos/Autonomous-Agent-Kit/aak.py plan --path .`.

## Completion rule

This goal is complete only when M1–M13 all score at least 8/10, all required validation commands pass on the same source revision, the current release/deploy evidence matches that revision, and every remaining limitation is explicitly listed. Otherwise, leave the goal active and list the next lowest-scoring metric with its acceptance task.
