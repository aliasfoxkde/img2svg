# Historical current-state audit — img2svg Vector Polish and output quality

**Audit date:** 2026-12-23  
**Repository:** aliasfoxkde/img2svg  
**Branch:** feat/vector-polish-and-share-workflow  
**Audited head:** f313fd1ab97b80844ecd5cc5c40d233764f31f6d  
**Base:** main at 6146903a109665897a89a8577107b9e7466845b2  
**Pull request:** [#12 — Vector polish, sharing, and native interfaces](https://github.com/aliasfoxkde/img2svg/pull/12) — open, draft, not merged.

> Historical snapshot. This report predates merge of PR #12 and release v0.4.0. Its branch, PR, CI, and source-state statements are not current. See [CURRENT-STATE-AUDIT-2026-12-24.md](CURRENT-STATE-AUDIT-2026-12-24.md) for the verified current state.

This document supersedes the older source-state findings in [FINAL-AUDIT.md](FINAL-AUDIT.md). That file remains useful for the original planning decisions, but its pre-implementation observations must not be treated as current truth.

## 1. Executive status

The implementation has advanced well beyond the original planning-only branch. Current code includes:
- local QR creation and SVG/PNG QR downloads;
- Copy SVG/CSS/HTML and a canonical FireCraft URL builder;
- direct FireCraft hash import up to the img2svg 500,000-byte policy;
- FireCraft's version-1 opener/message handoff for larger files, with a separate 16 MiB preflight;
- native URL sharing through the Web Share API;
- 1,500 px maximum trace resolution with a 700 px default;
- source-image context actions, API, CLI and MCP interfaces;
- SVG elliptical-arc conversion to cubic Béziers;
- an opt-in exact-only Vector Polish pass.

The implementation is **not yet a complete SVG cleanup/optimization engine**. Vector Polish currently removes exact redundant line anchors and cubic segments that exactly represent straight lines. It does not yet fit noisy line work to curves, simplify existing cubic chains generally, measure topology, canonicalize shared boundaries, or organize editable color layers.

The largest remaining correctness risks are:
1. post-process rounding currently reduces path coordinates to integer units whenever post-simplification or post-smoothing runs;
2. tiny-subpath filtering estimates area from segment endpoints only and does not adequately distinguish filled contours from stroke-only geometry;
3. gaps/seams need classified fixtures and fixes at their actual source, not simply larger morphology values;
4. VTracer's current mode is hard-coded to Cutout, although editable artwork and manufacturing output have different structural requirements;
5. the Kmeans/Histogram setting is represented in the UI but is not consumed by palette generation;
6. full-resolution image decode and repeated buffer copies still need memory-budget and performance work;
7. the editable SVG currently has per-color path fills, but does not expose a clean logical layer/group structure per color.

## 2. Current branch and validation snapshot

- Branch is 55 commits ahead of main, 0 behind at the audited head.
- PR #12 is open and remains a draft.
- Latest hosted PR CI run at the audited head: [run 51259176154](https://github.com/aliasfoxkde/img2svg/actions/runs/51259176154).
- Formatting, native/web Clippy, Rust tests, web unit tests, release WASM build, Trunk build, JavaScript tests and security/audit jobs passed in that run.
- The browser/WCAG job failed on one stale E2E assertion: e2e/share-workflow.spec.js:167 expects the resolution slider max to equal 700, but the current UI exposes 1500. This is a contract/test mismatch, not evidence that the current application failed to compile or that a visual defect was reproduced.
- Resolve the product contract explicitly. The current implementation allows up to 1,500 px and defaults to 700 px; tests should assert the 1,500 px maximum, the expected default/auto value, and the actual traced output dimensions. Do not blindly change product limits just to satisfy an old test.
- Earlier hosted runs 50944720371 and 50947967139 passed on older heads. They remain historical evidence only and do not override the latest red run.
- The previous 50.72% workspace line-coverage result was measured on an earlier checkpoint. Re-run coverage on the current final candidate before quoting it as current.

## 3. Confirmed code findings

### 3.1 FireCraft transport and large outputs

Current code is in crates/web/src/share.rs and crates/web/src/main.rs.

| Route | Current supported range | Transport |
|---|---:|---|
| Copy FireCraft Link | Up to 500,000 SVG bytes | Direct hash-import URL |
| QR Code | Only when that same direct URL fits QR Model 2 at ECC M | QR encodes the direct URL |
| Share via Device | Currently URL-only | Web Share API with direct URL |
| Open in FireCraft | Up to 500 KB | Direct hash-import URL |
| Open in FireCraft | Above 500 KB through 16 MiB | FireCraft v1 opener/postMessage handshake |
| Open in FireCraft | Above 16 MiB | Rejected before popup; Download SVG alternative |

The direct URL builder measures svg.len() (UTF-8 byte length) and base64url-encodes the exact SVG string passed to it. It does not minify or simplify that SVG. The actual URL is larger than the SVG because base64url expands the payload. Do not describe the 500 KB SVG threshold as a 500 KB URL limit or as a universal browser URL-length guarantee.

The open_in_firecraft comment still describes compacting before direct URL creation, but current code passes the SVG directly to firecraft_direct_url(). Update the stale comment so it accurately describes the current exact-byte contract.

**Recommendation:** keep both existing direct-link and same-session bridge routes. Do not raise the 500 KB cutoff based on guesswork. Add a file-based native share action when navigator.canShare({files}) confirms that the SVG File is shareable. This allows sharing the file to supported device targets; it does not guarantee that FireCraft appears as a recipient.

A same-browser FireCraft transfer using IndexedDB is a promising separate enhancement because the img2svg and FireCraft Pages apps are on the same HTTPS origin. It requires a coordinated FireCraft-side receiver change. Use a random one-time transfer ID, a short expiry, bounded payload size, deletion after import, and cleanup on cancellation/expiry. It is not cross-device sharing. A cross-device permanent/retrievable URL requires hosted storage or an equivalent public retrieval service, which is outside the current local-only scope.

### 3.2 Arc parser status has changed

The earlier audit said SVG A/a path commands became straight lines. That finding is superseded.

Current crates/core/src/svg.rs includes endpoint-to-center elliptical arc conversion, radii correction, rotation and large-arc/sweep handling, then emits cubic Bézier pieces of at most 90 degrees.

**Remaining work:** broaden differential tests for all flag combinations, rotated ellipses, undersized radii, zero radii, equal endpoints, relative commands and transformed paths. Retain the implementation and tests already added; do not reimplement the arc fix.

### 3.3 Post-processing can introduce coordinate shifts

In crates/core/src/svg.rs::post_process_paths(), if either post-simplification or post-smoothing is active, the updated segments are emitted with emit_segments(&updated, 2).

The current precision contract maps precision = 2 to whole-unit rounding. Therefore activating the live post-process controls can round every updated path coordinate to an integer SVG unit, even where the user only asked to simplify or smooth. This can alter curves, move boundaries, and create small visual gaps.

**P0 fix:** decouple geometric simplification/smoothing from output coordinate precision. Preserve source precision by default, or use a documented high-precision formatter. Add regression fixtures proving that enabling post-simplification alone does not unexpectedly integer-round untouched cubic coordinates.

### 3.4 Speck/subpath area measurement is incomplete

clean_paths() calls keep_large_subpaths(). The current area accumulator uses only each segment's endpoint. Cubic control points and curve shape do not contribute to the area estimate. It also does not maintain an explicit per-subpath closed/fill/stroke classification before area filtering.

This can make small-subpath filtering inaccurate for curved paths. SVG fill semantics also matter: an open subpath is implicitly closed for its fill operation, while its stroke remains open. A stroke-only line must not be treated as a zero-area filled speck.

**P0 fix:** parse the element's fill/stroke semantics and subpath closure separately. Calculate filled-contour area from adaptive curve flattening (or a validated analytic method). Preserve stroke-only/open geometry. Preserve hole relationships and fill-rule semantics.

### 3.5 Vector Polish is exact-only

Current crates/core/src/vector_polish.rs:
- supports Off and Conservative profiles;
- removes duplicate forward-collinear line anchors;
- collapses cubics only where the controls prove an exact monotone straight line;
- reports path/segment counts and whether geometry changed;
- leaves genuinely curved cubics alone.

Its max_deviation report currently remains zero because the exact-only transform has no measured deviation stage. Do not present this as a general vector optimizer or as evidence of curve quality improvement.

Required additions are curve fitting, existing-cubic chain simplification, bidirectional error metrics, protected corners/cusps/inflections, topology guards and region/shared-boundary handling.

### 3.6 Gap handling is backend- and cause-dependent

The current Potrace path creates a binary mask per palette color and traces each mask independently. seam_overlap expands each layer into neighboring foreground pixels inside the combined silhouette; it is a mitigation for a specific Potrace color-boundary gap. It currently defaults to 0; some auto profiles select 1.

connect_lines is a morphological closing operation on each layer mask. It can close broken strokes but can also bridge intentional gaps or close small holes. line_thickness modifies the entire layer mask. These are not interchangeable gap controls.

VTracer is currently hard-coded to Hierarchical::Cutout. VTracer 1.0 describes Cutout as a seam-free shared-boundary mosaic, while Stacked creates whole overlaid regions that are often easier to select, recolor and rearrange in design software. A single mode should not be assumed optimal for both an editable illustration and a plotter/coverage file.

**P0/P1 approach:** first reproduce and classify each gap; then choose the smallest applicable fix. Add a backend/profile choice for VTracer Stacked vs Cutout only after testing both on the same corpus. Do not globally increase overlap or line thickness to hide a rendering, rounding, preprocessing, or quantization defect.

### 3.7 Palette quantizer option is currently ineffective

Settings and the UI carry Quantizer::Histogram and Quantizer::Kmeans. However, the current palette_for() signature takes image, count, palette mode and monochrome only. Both prepare() and prepare_layers() call it without settings.quantizer.

The current implementation itself uses a 5-bit histogram, weighted/farthest center seeding and Lloyd iterations. The UI choice therefore does not currently select a distinct algorithm.

**P0 fix:** either implement truly distinct, tested quantizer paths and pass the selected value through both preparation routes, or remove/disable the misleading Kmeans option until it exists. Verify behavior through palette output tests, not just settings serialization.

### 3.8 Color paths are not yet clean logical color layers

Potrace emits its color paths while iterating the palette; VTracer emits individual colored paths. Neither currently provides the full editable output contract described in OUTPUT-QUALITY.md: named logical color groups, stable IDs, profile intent, and paint-order-aware organization.

The output pipeline must not group or sort all paths by color without checking overlap. SVG uses a painters model: later elements paint over earlier ones. Moving interleaved paths into a single color group can change visible stacking.

### 3.9 Input memory and performance

Current limits:
- upload size limit is 10 MB;
- default trace resolution is 700 px;
- current UI/core maximum resolution is 1,500 px;
- auto profile currently chooses a starting range around 500–700 px.

The browser path can read all source bytes and decode the image at native dimensions before downsampling into a smaller canvas. A 10 MB compressed-file limit is not a reliable decoded-memory limit. JPEG XL also needs an explicit decode/resource policy.

RgbaImage::new() currently checks width * height * 4 without checked multiplication. Add checked dimension arithmetic.

Known potential allocation/CPU hotspots:
- source Blob read and data.to_vec() into the WebAssembly entry point;
- cloning the decoded RGBA image for the Potrace attempt and fallback;
- RgbaImage::to_buffer() cloning the full pixel vector;
- full-size blur/resize buffers;
- palette assignment plus per-layer pixel-index vectors;
- full-size RGBA mask allocation and repeated per-layer fills;
- repeated geometry parse/post-process/serialize work inside refresh_edits() during color-only edits;
- morphology helpers that scan a square neighborhood for each pixel.

These are optimization candidates, not proven bottlenecks. Measure before changing algorithms.

## 4. Recommended output contracts

See [OUTPUT-QUALITY.md](OUTPUT-QUALITY.md). Three distinct outputs are recommended:

1. **Editable SVG** — default; named logical color layers where paint order permits, stable IDs, separate editable path objects, correct holes and fills, no unsafe reordering.
2. **Optimized SVG** — safe structural/numeric simplification with explicit tolerances and no surprise loss of editability.
3. **Cut/Plotter SVG** — topology-aware non-overlapping region coverage, shared boundaries, and contour semantics appropriate for fabrication.

Do not implement a single “merge all same-color paths” pass as the layer model. Keep path objects separate within logical color groups and preserve compositing order.

## 5. Prioritized work

### P0 — correctness and contract defects
1. Fix post-process coordinate rounding.
2. Fix cubic-aware filled-area measurement and open stroke handling.
3. Make the resolution E2E assertion match the current 1,500 px UI contract while checking the 700 px default and actual traced dimensions. Resolve the latest CI failure.
4. Wire or remove the ineffective quantizer option.
5. Add a classified gap corpus; distinguish seam, morphology, source alpha, quantization, smoothing precision and preview-only artifacts.
6. Update stale FireCraft sharing comments and document actual raw SVG byte limits.

### P1 — final output quality and editability
1. Add adaptive Bézier fitting and simplification of existing cubic chains.
2. Add topology and region adjacency diagnostics before any shared-boundary mutation.
3. Add VTracer Stacked/Cutout selection for output intent, then select evidence-based defaults.
4. Implement named color-layer grouping without reordering interleaved painted objects.
5. Add Editable / Optimized / Cut-Plotter profiles and tests.
6. Add native SVG file sharing and coordinate IndexedDB transfer with the FireCraft repository if approved.

### P1 — memory and performance
1. Preflight decoded dimensions and pixel budget before expensive allocations.
2. Use checked image dimension/byte arithmetic.
3. Record per-stage timing and output complexity.
4. Separate geometry transforms from color-only refreshes and cache the immutable derived geometry.
5. Profile clone/buffer/mask/palette hot paths; then optimize the measured bottlenecks.
6. Benchmark release opt-level = "s" against 2 and 3; retain the size/speed trade-off based on actual wasm bundle and latency results.
7. Consider morphology algorithms or SIMD only after profiles justify the complexity.

## 6. Scope boundaries

In scope:
- Rust core and Rust/Leptos web app;
- editable output organization, quality profiles and vector geometry;
- gap diagnosis/fixing and performance instrumentation;
- FireCraft handoff options and integration coordination;
- API/CLI/MCP settings parity where new options are shared by the engine.

Out of scope unless separately approved:
- broad migration of the legacy Node site application;
- server-side image uploads or hosted URL shortening;
- cloud-based rendering, AI inference, VAE/diffusion or non-deterministic image cleanup;
- FireCraft import-protocol changes without a coordinated FireCraft task/PR;
- aggressive auto-smoothing or forced symmetry;
- regrouping/reordering artwork solely to reduce path count;
- speculative SIMD or multi-threading changes without measurements.

## 7. Definition of ready for final release

The work is ready only when:
- the current PR CI is green on the final head;
- P0 geometry and settings correctness issues are fixed;
- the gap corpus has before/after evidence;
- editable-layer and paint-order tests pass;
- curve optimization has bounded error and topology evidence;
- FireCraft direct and bridge imports have live integration evidence;
- physical QR scanning is recorded for representative devices, or retained as an explicit known limitation;
- large-image preflight and memory/performance tests pass;
- documentation matches actual current source, with unsupported options and constraints identified honestly.
