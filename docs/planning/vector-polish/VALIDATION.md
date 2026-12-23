# Vector Polish — validation strategy and acceptance thresholds

## 1. Validation philosophy

The goal is not just fewer paths or smaller SVGs. A successful result should have simpler geometry while remaining visually faithful and topologically correct.

Every change must be evaluated against:
1. geometric deviation;
2. topology and region integrity;
3. visual quality at multiple scales;
4. complexity reduction;
5. runtime and memory.

Do not merge based on unit tests alone.

## 2. Baseline before implementation

> The first subsection below is the original 2026-12-21 pre-implementation baseline. Its source defects and blocked-run notes are historical. Use Section 11 and CURRENT-STATE-AUDIT-2026-12-23.md for the latest implementation/CI status.

### Initial run on `feat/vector-polish-and-share-workflow`

- Branch head: `71f397b23ebe345999d7ab2b491b5654200969e1`; `main`: `b9978addcc36653c68e559f5e588d102542dff31`.
- The branch is one commit ahead of the recorded `main` SHA. Working tree was clean before this implementation pass.
- `cargo fmt --all -- --check`: passed before edits. `npm test`: passed, 6/6.
- `cargo test -p img2svg-core -p img2svg-server` was not admitted yet: the host lease wrapper reported another active Cargo process (`2290889:cargo`). It is still queued; no Rust test result is claimed.
- `cargo clippy` was blocked by the managed build admission hook and has not run. The web build and browser checks have not run.
- Source recheck: `svg_text` is set by `refresh_edits()` from `base_svg` after edits and is the value read by Preview/Download and the current sharing handlers. `compact_svg_for_share_link()` previously applied path smoothing/simplification after minification. The direct-share handler previously replaced an oversized URL with the generic img2svg homepage. The pre-existing `open_in_firecraft()` path had no source-side 16 MiB bridge preflight.
- This is a source/test baseline only. Corpus metrics and visual baselines remain uncollected.

### Implementation checks

- `cargo test --locked -p img2svg-core -p img2svg-server`: **128 passed**, 1 ignored benchmark, 0 failed on 2026-12-21. This includes arc parsing, a 1,001-sample unit-circle radial-error test (<0.00028 units), and the exact-only Vector Polish tests.
- `cargo test --locked -p img2svg-web --bin img2svg-web`: **7 passed**, 0 failed on 2026-12-21. Tests cover lossless URL construction/Unicode filename encoding, 499,999/500,000/500,001-byte direct-link boundaries and typed over-limit failure, CSS/HTML embedding, safe filenames, deterministic QR SVG with a four-module quiet zone, QR capacity errors, and inclusive 16 MiB bridge limit behavior. Web package unit count is 7; current clipboard/source-menu code is checked by wasm build and browser E2E.
- `cargo check --locked -p img2svg-web --target wasm32-unknown-unknown`: passed on 2026-12-21 after the share-module extraction and secure-context fallback.
- `cargo build --locked -p img2svg-web --target wasm32-unknown-unknown --release`: passed on 2026-12-21.
- `cargo check -p img2svg-web --target wasm32-unknown-unknown`: passed with `qrcodegen 1.8.0` and the first share/QR integration.
- `npm test`: **6 passed** on 2026-12-21; JavaScript `node --check` loop passed.
- `npm audit --omit=dev`: **0 vulnerabilities**. `cargo audit` exited successfully with one allowed warning: `paste 1.0.15` is unmaintained (RUSTSEC-2024-0436); no affected vulnerability was reported.
- `actionlint` passed for `ci.yml`, `deploy-pages.yml` and `release.yml`.
- `cargo fmt --all` and `git diff --check` passed after the latest edits.
- The first web native test rerun found that the extracted QR canvas module needed `wasm_bindgen::JsCast`; the import was fixed and all five web tests now pass.
- Hosted run `50944720371` passed security, JavaScript, format, native/web Clippy, Rust and web tests, release WASM, Trunk, and browser E2E. E2E covered source clipboard paste/copy, optional tiny-detail default 10, original SVG SHA-256, lossless FireCraft link, PNG QR decoding to that exact URL, keyboard close/focus behavior, no external requests, 390 px bounds, and WCAG 2.1 AAA axe tags. Earlier runs showed the encoder correctly disables QR when the current lossless payload exceeds one symbol, exposed a focus timing issue and a mobile width cascade override; both were fixed and rerun green. Final boundary expansion run `50946169194` passed on commit `c8aca50`; run `50947967139` on `03f7552` passed all configured jobs with the new 16 MiB bridge boundary test.
- Manual Pages deployment `50992927032` published `bcb64b0` to https://aliasfoxkde.github.io/img2svg/. Its Trunk build and Pages deploy both passed. A Chromium test against that public URL dispatched a real right-click to Source Image and found the visible menu items Paste image from clipboard, Copy source image as PNG, Download original image, and Clear source image. The feature branch was temporarily added to the `github-pages` environment allowlist for this deployment, then removed; only `main` remains allowed for future deployment jobs.
- Fresh `cargo llvm-cov --locked -p img2svg-core -p img2svg-server -p img2svg-web --all-targets --lcov --output-path target/coverage/lcov.info`: workspace 4,907/9,675 executable lines (50.72%); `vector_polish.rs` 220/221 (99.55%), `svg.rs` 1,194/1,287 (92.77%), `share.rs` 184/220 (83.64%), `auto.rs` 306/314 (97.45%) and `preprocess.rs` 726/746 (97.32%). Native coverage excludes browser-only execution paths; the repository-wide 99% goal is not met.
- Clippy native and wasm checks passed in the earlier checkpoint. Current source changes pass `cargo check --locked -p img2svg-web --target wasm32-unknown-unknown`; source-menu browser and current AAA evidence passed in hosted CI run `50944720371`. QR scanner checks, FireCraft import integration, visual corpus review and performance profiling remain unrun. Vector Polish curve fitting, topology analysis, corpus and metrics remain incomplete.
- Hosted Playwright ran the real upload-to-share path and correctly failed the initial full-page AAA scan on contrast findings in preset/trace/status/estimate/share-heading UI. The second run confirmed the earlier estimate/share-heading/hover fixes and found two remaining light-theme contrast values: primary button white on #b45309 (5.02:1) and preset label #854d0e on white (6.85:1). The preset was corrected, but the next run exposed the Trace Image control at 6.85:1 through an equal-specificity `.btn.primary` override. Both primary overrides are now darkened further; hosted run `50944720371` passes the AAA scan. QR PNG decode, no external requests and 390 px bounds are asserted by the same suite. A local Trunk attempt was stopped because the Cargo admission wrapper saw its own Trunk parent as an active build and waited on itself; the guard was not bypassed. Direct release WASM Cargo build and hosted Trunk/browser build passed in run `50944720371`.

Record:
- current main SHA / branch creation SHA;
- Rust and target toolchain versions;
- current workspace test counts and exact CI commands;
- web build status;
- corpus commit/sample manifest;
- raw trace path/subpath/line/cubic counts and SVG bytes;
- trace and render time.

Do not trust historical test counts in old roadmap notes; run current commands.

## 3. Test corpus

Each artwork category must include at least two independent inputs where practical.

| Category | Required cases | Critical invariants |
|---|---|---|
| Logo/icon | flat 1–6 color, sharp corners, round marks | corner location, symmetry not forced, hole preservation |
| Poster/graphic | multicolor hard-edged regions | palette stability, shared boundaries, layer order |
| Flat illustration | clean curves, several fills | clean Béziers, no seams |
| Shaded illustration | gradients/soft details | don't quantize away gradients or over-simplify regions |
| Line art | thin strokes, closed loops, open strokes | no dropped open paths, no collapsed lines |
| Noisy scan | small flecks and rough contours | remove noise without erasing intentional details |
| Organic illustration | irregular contours | preserve organic variation, avoid primitive snapping |
| Topology stress | holes, nested shapes, narrow necks, near-touching regions | component/hole count and containment unchanged |
| Transparency | alpha edges and transparent background | no dark halos or unintended fills |
| Small/large viewBox | tiny shapes and large coordinate spans | scale-aware tolerance and numeric stability |

Include current `samples/` and `crates/web/samples/` where they are the intended shipped corpus. Keep licensing/provenance metadata intact.

## 4. Unit and property tests

### Path parser/serializer
- Every supported command: M/m, L/l, H/h, V/v, C/c, S/s, Q/q, T/t, A/a, Z/z.
- Repeated coordinate groups; negative numbers; decimals; scientific notation; adjacent signs; empty input; malformed/truncated sequences.
- Arc edge cases: zero radii; same start/end; large and small arc flags; sweep both directions; rotation; radii correction; relative coordinates.
- Round-trip by comparing sampled geometry, not only string equality.
- No unsupported command may silently become a line or disappear.

### Geometry
- Flat line; collinear points; near-straight curves; shallow arcs; high curvature; inflection; cusp; loop; repeated points; zero-length segments.
- Open and closed subpaths.
- Multiple subpaths and holes.
- Corner anchors remain fixed within epsilon.
- Smooth-run joins satisfy the specified tangent continuity.
- Fit errors are bounded in both directions.
- Fit output deterministic across repeated runs.

### Topology
- No added/removed connected components.
- No added/removed holes.
- No new self-intersections.
- No winding/fill-rule inversion.
- No collapsed neck or lost narrow gap.
- Neighboring regions remain edge-matched within a strict seam tolerance.
- If topology cannot be proven for an unsupported case, polish must skip that case.

### Cleanup
- Open strokes are never removed solely because enclosed area is zero.
- Small closed noise islands are removed only under explicit policy.
- Small intentional details survive the logo/illustration corpus.
- Cubic area estimation is validated against high-resolution numerical integration or known analytic cases.

### UI
- Copy SVG / CSS / HTML success, failure and denied clipboard access.
- Copy CSS works for normal path-based SVGs and gradient SVGs.
- Copy HTML safely encodes filenames and SVG data.
- Oversized FireCraft Link is rejected with a clear message; Open in FireCraft still uses the large payload bridge.
- FireCraft direct hash and postMessage integration both work with a known sample.
- Menu trigger, Escape, Tab, outside click, focus return, keyboard and screen reader semantics.
- Preview, download, all other export formats and status feedback remain functional.

## 5. Geometry quality gates

These are initial conservative engineering gates. If the agent proposes different values, it must document why and support the change with corpus evidence before adopting them.

- **Symmetric boundary error:** default profile target max sampled deviation <= 0.75 document units at a 1000-unit longest viewBox edge; use percentile error too, not just max.
- **Protected anchors:** maximum displacement <= 0.25 document units, unless a profile explicitly permits greater displacement and tests justify it.
- **Topology:** zero unapproved component-count, hole-count, fill-rule, self-intersection or region-adjacency changes.
- **Shared boundaries:** paired edges must remain coincident within 0.1 document units after common-boundary reconstruction; otherwise skip that region pair.
- **Output complexity:** demonstrate a meaningful reduction on noisy/stair-stepped cases (target >=20% fewer curve/line segments on a majority of those fixtures) without forcing reductions on already clean art.
- **Clean inputs:** no material increase in complexity or visible degradation; no-op or near-no-op is acceptable.
- **Determinism:** repeated output bytes must match for the same build/input/options.

The max-error threshold must be measured after viewBox normalization. It is not a promise that every artwork should be modified.

## 6. Visual review procedure

For every corpus input, save or generate:
- source raster;
- original tracer output;
- polished output;
- absolute or exaggerated difference view;
- metrics summary.

Review at:
- 100% native output scale;
- 200% zoom for edge defects;
- thumbnail size for visual hierarchy and shape recognition.

Check specifically:
- logos: brand silhouette, corner fidelity, counters/holes;
- line art: stroke continuity and preserved thin gaps;
- illustrations: organic form and important internal details;
- multicolor: seams, overlaps, edge ownership, layer order;
- small details: no accidental deletion or closure.

A reviewer should be able to toggle raw/polished versions easily. Do not sign off solely on a numeric score.

## 7. Performance gates

Benchmark on a recorded machine/toolchain and include:
- 500 px, 900 px and 1500 px longest-edge images;
- low- and high-complexity outputs;
- 1, 8, 32 and 128 paths/subpaths where fixtures allow;
- both Potrace and VTracer generated SVGs.

Initial target:
- median Vector Polish latency below 250 ms for a typical 900 px simple/medium graphic;
- 95th percentile below 1 s for typical 900 px inputs;
- no unbounded recursion or pathological quadratic blow-up on large/noisy paths;
- memory remains bounded and does not duplicate large input buffers unnecessarily.

These are targets, not excuses to degrade geometry. If not met, profile and optimize before enabling polish by default.

## 8. Build and test gates

Run the exact repository CI commands as they exist on the branch. At minimum:

```sh
cargo fmt --all --check
cargo clippy -p img2svg-core -p img2svg-server --all-targets -- -D warnings
cargo clippy -p img2svg-web --target wasm32-unknown-unknown -- -D warnings
cargo test -p img2svg-core -p img2svg-server
cargo build -p img2svg-web --target wasm32-unknown-unknown --release
npm ci
npm test
```

Also run:
- existing JavaScript syntax checks from `.github/workflows/ci.yml`;
- `cargo audit`;
- `npm audit --omit=dev` (report existing advisories honestly);
- `npm run check:engines` / `npm run check:wasm-parity` when legacy engine files are touched or parity is part of CI;
- browser tests/manual checks for the web UI.

Do not claim that a build/test passed unless it was actually run. Include exact output, CI run links or logs in the PR.

## 9. PR evidence template

The final PR should include:

- Branch/base SHAs.
- Phase/task checklist and key commit list.
- Before/after corpus summary (counts, SVG size, max/p95 deviation, topology result, runtime).
- A small set of representative source/raw/polished comparisons.
- Commands run and pass/fail state.
- UI screenshots or screen recording at desktop and mobile widths.
- FireCraft integration test result.
- Known unsupported SVG cases and fallback behavior.
- Any default setting changes and why they are safe.


## 10. QR and device-sharing validation

### Canonical payload builder
- Verify Copy FireCraft Link, QR and Share via Device produce byte-identical canonical URLs for the same final SVG/name.
- Round-trip the base64url payload back to the exact intended final SVG bytes (or a documented lossless minified equivalent if that is the agreed contract).
- Verify share generation does not apply geometric smoothing or simplification.
- Test Unicode filename, path traversal/separators, quotes, HTML metacharacters, control chars, empty names, long names and URL-encoding.
- Test payload size immediately below, at and above the 500,000-byte cutoff using UTF-8 byte lengths; ensure no truncation and no generic landing-page fallback.
- Test FireCraft message-bridge payloads immediately below, at and above the 16 MiB external-import ceiling; verify img2svg rejects oversized payloads before opening a popup and provides a Download SVG alternative.
- Independently test FireCraft's external-import 16 MiB ceiling and the existing opener bridge with current protocol fixtures.

### QR generation and rendering
- Unit-test QR matrix generation at error-correction M for short URL, normal import URL, near-capacity URL and over-capacity URL.
- Assert the decoded QR contents equal the canonical FireCraft import URL exactly.
- Verify the smallest fitting version is selected and an over-capacity URL returns a clear unavailable result.
- Verify the quiet zone is at least four modules on every side; no embedded logo, low-contrast style, transparency ambiguity or anti-aliased edges.
- Test generated SVG validity and PNG pixel dimensions/module alignment. Every dark/light module must map to a crisp region.
- Scan actual generated SVG/PNG from desktop display and print-sized output using at least one iOS camera/scanner and one Android camera/scanner where devices are available. Add a deterministic decoder-based CI test as a supplement, not a replacement for real scanning.
- QR action must not use a remote API, upload artwork or encode an opener-dependent `postMessage` URL.

### Web Share API
- Supported secure context: verify title/URL payload and success state.
- Unsupported API / insecure context: confirm fallback copies the actual canonical FireCraft link.
- User cancels (`AbortError`): status reports cancellation, never success.
- Rejected share promise / `NotAllowedError` / data errors: report useful failure and do not silently swallow the rejection.
- Verify the API is called synchronously on click while transient user activation is available.
- Test Android Chrome, iOS Safari where available, and desktop browsers without Web Share support.

### UI and accessibility
- Test QR dialog open/close, Escape, focus return, accessible title/description, and disabled/capacity explanation.
- Test all actions using keyboard, screen reader and touch.
- Verify status announcements for clipboard, native share, QR generation, popup blocking, timeout and capacity errors.
- Confirm the Share disclosure and QR dialog remain within viewport at narrow width and 200% zoom.

### Source image clipboard and resolution

- Open the source context menu with pointer and keyboard; verify viewport clamping, keyboard focus entry/return, Escape and outside close.
- Write a real `image/png` clipboard item, paste it into Source Image, copy it back as PNG, decode the copied item and compare dimensions/pixels. Exercise empty clipboard and denied permission paths.
- Download the original fixture from Source Image and compare its SHA-256 to the uploaded bytes; this must remain lossless even when tracing is capped.
- Upload a 1400×900 raster, verify the trace slider maximum is 1,500 px and the default value is 700 px, trace without changing the default, and verify the result viewBox is 700×450 with aspect ratio preserved. Also set a higher resolution and verify the resulting viewBox dimensions and aspect ratio.
- Check flat/opaque uniform-border fixtures may enable auto removal; textured borders and any existing alpha must leave it off. Manual removal remains testable as an explicit user choice.
- Confirm `Settings::default().simplify == 10`, auto-profile suggestions retain 10, the Optional parameters disclosure is collapsed by default, and the speck-heavy regression removes isolated dots while keeping the primary shape. Compare speed and appearance on a real corpus before calling the quality impact negligible.

### Large inputs, performance and SIMD

- Measure decode/profile/resize/preprocess/trace/export separately on a versioned format and dimension corpus. Record median/p95, peak RSS/JS heap, allocations, worker stalls and binary size before proposing optimization.
- Cover oversized SVG dimensions, decompression-heavy rasters and JPEG XL fallback. Add preflight limits before large decoded allocations; confirm failures are informative and do not freeze the UI.
- Compare scalar/auto-vectorized and SIMD candidates on native and wasm builds. Keep the stable Rust toolchain and scalar compatibility path; accept SIMD only with a repeatable end-to-end improvement and output equivalence.
- Repeat large-image traces and cancellations on desktop and low-memory mobile; assert no stale jobs overwrite the current source and decoded buffers are released.

### Privacy and network
- Inspect browser network requests during link creation, QR generation, CSS/HTML copy and QR downloads.
- Confirm there are no artwork uploads, third-party QR API calls, link-shortener requests, tracking parameters or analytics added by this work.


## 11. Current-head validation addendum — 2026-12-23

### Exact audited source and CI state
- Branch: feat/vector-polish-and-share-workflow.
- Audited head: f313fd1ab97b80844ecd5cc5c40d233764f31f6d.
- Base: main at 6146903a109665897a89a8577107b9e7466845b2.
- PR: #12, open and draft; not merged.
- Latest hosted PR run: https://github.com/aliasfoxkde/img2svg/actions/runs/51259176154.
- In that run, formatting, native/web Clippy, Rust tests, web unit tests, release WASM build, Trunk app build, JavaScript tests and security/audit checks passed.
- The browser/WCAG job failed at e2e/share-workflow.spec.js:167 because it expects the resolution slider max attribute to be 700, while the current source/UI exposes 1500. This is the current blocking CI failure. Update the test to assert the actual intended contract: maximum 1500, default 700, and result viewBox dimensions based on the selected value. If the desired product contract is instead a 700 px maximum, change source/settings/UI and tests together rather than masking the mismatch.
- Older green runs are not evidence for the current head. Re-run complete CI after the contract correction.

### P0 geometry regression tests
- post_process_paths: enable only post_simplification on a fixture whose cubic coordinates contain fractional values; assert unrelated coordinates are not rounded to integer units.
- post_process_paths: enable only post_smoothing; assert precision behavior is explicitly controlled and the source curve remains within the declared deviation.
- Run the above tests against open paths, closed paths, multiple subpaths and cubic-heavy paths.
- clean_paths: add cubic contours with identical endpoints but different control handles/true areas to prove that area measurement uses curve geometry rather than endpoints alone.
- clean_paths: add stroke-only/open paths with and without fills. Ensure stroke-only geometry is not removed as zero-area; ensure filled open subpaths follow SVG fill semantics and are not incorrectly treated as stroke-only.
- Add holes, nested contours, evenodd/nonzero fill-rule, self-intersection and narrow-neck fixtures. Validate the rendered result and component/hole counts.
- Ensure min_area and Settings.simplify tests describe different controls and cannot be confused.

### Gap/seam corpus and diagnosis
For every visible gap fixture, record:
- source image hash and dimensions;
- tracer backend and hierarchy/mode;
- raw SVG output before any post-processing;
- post-processed SVG;
- rendered diff at high and normal zoom;
- whether the gap exists in browser rendering, downloaded SVG, and FireCraft after import.

Include distinct cases:
1. adjacent Potrace color masks with hairline gaps;
2. VTracer Cutout shared-boundary fixture;
3. VTracer Stacked overlap fixture;
4. thin open strokes and broken lines;
5. transparent edges and alpha transitions;
6. gradient/region edge transitions;
7. a gap introduced only after smoothing/simplification;
8. a display-only seam caused by rasterization scale.

Test seam_overlap at 0, 1 and 2 px only on relevant Potrace fixtures. Test connect_lines and line_thickness independently. Assert no new holes, merged components, closed intentional gaps or loss of narrow features. Do not adopt a new global default from a single sample.

### VTracer mode and editable layer validation
- Compare Stacked and Cutout on the same logo, illustration, shaded image, and plotter fixture.
- Assert visual similarity separately from editability/coverage semantics.
- For Stacked/editable output, test selecting, recoloring, hiding and moving one shape without exposing an unintended hole behind it.
- For Cutout/coverage output, test shared boundaries, non-overlap, holes, component count and duplicate cut edges.
- Check FireCraft import and an independent SVG editor. Record limitations separately for each.
- Test a same-color object that is interleaved with and overlaps a different-color object; grouping by color must preserve SVG paint order.

### Editable SVG structure
- Verify deterministic IDs across repeated exports from the same input/settings.
- Verify logical color-layer membership without merging distinct paths by default.
- Test overlapping same-color shapes, holes, opacity, strokes, clipping, gradients and interleaved z-order.
- Verify path count and group count metrics. A grouping operation must not be credited as a geometry simplification.
- Round-trip through the FireCraft importer and compare layer/object structure and rendered output.

### Quantizer truthfulness
- Test that Histogram and Kmeans settings produce their documented different behavior on fixtures when both are offered.
- Verify both Potrace prepare_layers and VTracer prepare routes consume the selected quantizer.
- If only one actual algorithm is implemented, ensure the UI/API/schema do not falsely present a second option as functional.
- Measure rare-color retention, dominant-color error, palette stability across reruns and resulting region topology.

### Image resource and memory safety
- Test zero dimensions, dimensions near integer overflow, enormous dimension metadata, extremely wide/tall images, high megapixel count, decompression-heavy raster and malformed JPEG XL output.
- Assert checked multiplication for width × height × channels and a consistent decoded-pixel budget across browser, Rust and JPEG XL decode paths.
- Test cancellation/replacement while a large image is decoding/tracing. Stale work must not overwrite the currently selected source.
- Record peak browser heap where available and native peak RSS for comparable fixtures.
- Ensure original-source download remains byte-exact even when tracing input is downsampled.

### Performance and cache evidence
- Record baseline and candidate median/p95 per stage: decode, resize, preprocess, palette, masks, trace, path parse, polish, topology, SVG serialization and color edit refresh.
- Record output bytes, path/subpath/segment counts and peak memory for each fixture.
- Verify color-only edits do not rerun geometry processing once geometry caching is implemented.
- Compare release opt-level s, 2 and 3 for both WASM byte size and real browser trace latency; use identical input and environment.
- Benchmark morphology optimization against current output for every radius before accepting it.
- SIMD changes require a tested WASM fallback/selection strategy and output equivalence. A native-only benchmark is insufficient.

### Large-file sharing and FireCraft
- Test direct URL threshold immediately below, at and above 500,000 SVG bytes. Assert that QR and URL Share only enable for actual valid direct URLs.
- Test FireCraft bridge 16 MiB minus one, exact limit and plus one; verify no popup opens above the supported bridge limit.
- Live-test the current direct hash import and v1 message handshake with a representative vector document in FireCraft.
- Test native SVG File sharing with navigator.canShare({files}) and navigator.share({files}) on each supported platform; do not assume the native target is FireCraft.
- If IndexedDB handoff is implemented, test same-origin access across the two app paths, one-time token consumption, TTL expiry, cleanup and browser restart/crash behavior.
- QR codes remain direct URLs; a QR is not a substitute for the opener bridge or a large-file transport.

### Acceptance policy
Do not mark the current CI gate complete until the latest 1,500 px versus 700 px assertion mismatch is resolved on the current head. Do not mark output quality complete on unit tests alone: geometry, render, editability, topology, device import and performance evidence are separate acceptance dimensions.
