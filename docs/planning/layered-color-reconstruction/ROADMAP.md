# Layered Color Reconstruction — implementation roadmap

Status: planned; mark tasks complete only with code and validation evidence.
Branch: feat/layered-color-reconstruction
Base: main / v0.6.0 source baseline, f5151ba486f4907a0a8a86f75c9c8ada6fb046ba

## Delivery rules

- Work only on this branch. Do not merge, tag, publish or deploy.
- Keep Potrace and VTracer as working baselines.
- Implement deterministic Rust core logic shared by native and WASM.
- Add focused tests with each behavior change.
- Update this roadmap and VALIDATION.md with exact outcomes, commands and limitations.
- Keep tasks atomic; avoid unrelated refactoring of the large web main module.
- Never call work complete from source inspection or compilation alone.

## Phase 0 — baseline and contracts

- [ ] Confirm branch ancestry; reconcile main changes safely if main advanced.
- [ ] Run current core/web tests and quality benchmark on the actual checkout. Record commit, toolchain, host and browser.
- [ ] Capture unchanged Potrace and VTracer outputs for the current sample corpus: rendered metrics, SVG bytes, path/segment count and stage timing where available.
- [ ] Add deterministic fixtures for interleaved paint order, holes, thin outlines, transparency, connected/disconnected same-color objects, single gradients and multiple gradients.
- [ ] Re-read docs/planning/vector-polish/OUTPUT-QUALITY.md and resolve output-contract conflicts before changing SVG structure.

Gate: baseline is recorded and existing tracer tests pass.

## Phase 1 — third tracer mode and shared settings

- [ ] Add Tracer::LayeredColor with serialized value layered_color; keep Potrace default.
- [ ] Update exhaustive enum matches, auto-profile code and serializers/deserializers.
- [ ] Add Layered Color · experimental to the Tracer dropdown with a concise contextual hint.
- [ ] Update settings initialization, restore, reset, sample, preset and persistence paths.
- [ ] Add explicit trace_image() dispatch to a dedicated core function/module; never fall through to VTracer.
- [ ] Ensure API, CLI and MCP accept/document the shared Settings value and call the same core engine.
- [ ] Add serde round-trip, old-settings JSON, default and clamping tests.
- [ ] Keep the new mode manual-only; do not select it from Auto yet.

Gate: the browser reaches a distinct core entry point and native tests exercise it; existing modes remain unchanged.

## Phase 2 — region map and solid-color MVP

- [ ] Define typed region/component models with deterministic order/IDs and bounded allocations.
- [ ] Build edge-aware region proposals from the original source before final palette assignment.
- [ ] Compare VTracer Stacked, connected-component extraction, region-adjacency merging and seeded/edge-aware segmentation. Record why the chosen method wins.
- [ ] Keep adjacent same-color pixels together; split disconnected same-color objects into separate components.
- [ ] Preserve holes, transparency, antialiasing, narrow necks and meaningful small features.
- [ ] Route non-gradient pixels through existing palette/quantizer logic without changing defaults.
- [ ] Trace flat regions with a deterministic backend and keep paths independently editable.
- [ ] Assemble stable logical color-layer metadata/groups without changing painter's order.
- [ ] Add structural SVG tests and raster-equivalence/topology tests for overlapping/interleaved regions.
- [ ] Report paths, subpaths, components and SVG bytes in the quality benchmark.

Gate: flat-color artwork has compact, editable one-logical-layer-per-color structure with no material visual or topology regression.

## Phase 3 — per-region gradients before palette fragmentation

This is the defining feature. Do not call Layered Color usable until it works.

- [ ] Separate whole-document gradient detection from region-gradient fitting in the core API.
- [ ] Bypass the document-wide gradient short circuit for Layered Color only; preserve it for legacy tracers.
- [ ] Generate edge-aware candidate regions from source pixels before quantization can split a gradient into shade bands.
- [ ] Implement path/mask-aware source sampling. A bounding-box-only sampler is insufficient.
- [ ] Fit linear, radial and supported mesh models per region; derive parameters only from pixels inside that region.
- [ ] Score fit confidence using color spread, residual/error, spatial coherence, boundary evidence and sample coverage.
- [ ] For accepted fits, collapse all region shades into one gradient-filled vector object and exclude those pixels from solid palette assignment.
- [ ] Preserve uncertain, textured, noisy and low-confidence candidates as ordinary flat-color vector regions.
- [ ] Support multiple independent gradients in one SVG, including different directions/types alongside flat-color regions.
- [ ] Generate unique deterministic gradient IDs, correct source-space coordinates and resolvable url references.
- [ ] Ensure gradient stop count does not increase solid Color Layers count.
- [ ] Preserve transparency and partial alpha; do not require the entire source to be opaque.
- [ ] Add fixtures for small/local gradients, high-contrast neighbors, irregular masks, overlaps, holes, JPEG noise and mixed flat/gradient artwork.
- [ ] Ensure the old region_gradients gate cannot suppress other region gradients merely because one gradient already exists in defs.

Gate: documents with two or more gradients plus flat shapes produce separate gradient-filled vector regions and solid-color layers; no document-wide gradient replaces the composition.

## Phase 4 — geometry, cleanup and overlap

- [ ] Compare backends and VTracer Stacked/Cutout semantics on identical flat, shaded, mixed and plotter fixtures.
- [ ] Simplify contours with bounded geometric error and protected anchors.
- [ ] Preserve corners, cusps, thin strokes, narrow necks, holes, nested contours and region junctions.
- [ ] Diagnose seams by stage; do not globally increase seam_overlap, connect_lines or line_thickness to hide unrelated problems.
- [ ] Apply controlled overlap only where a measured seam defect needs it, without expanding the outer silhouette.
- [ ] Keep raw source trace immutable and regenerate from it when options change.
- [ ] Add self-intersection, component-count, hole-count and boundary-distance checks where feasible.
- [ ] Measure path count, segment count and output bytes; fewer paths alone are not success.

Gate: complexity is reduced on target artwork with no unacceptable visual/topological regression.

## Phase 5 — editor, settings and UI

- [ ] Reuse existing controls first; add only evidence-backed Layered Color fields.
- [ ] If needed, add edge sensitivity, minimum region size and gradient confidence with serde defaults and explicit clamps.
- [ ] Show mode-specific controls only when Layered Color is selected; keep the UI compact, accessible and responsive.
- [ ] Explain solid color layers versus region paths and gradient fills.
- [ ] Verify recolor, hide, delete, merge and reorder on gradient-filled objects and logical color layers.
- [ ] Preserve stable IDs and gradient references when edited SVG is rebuilt from base SVG.
- [ ] Verify presets, reset, sample settings, persistence, API, CLI and MCP.
- [ ] Display experimental status and report actual fallback/error behavior; do not silently misreport the selected tracer.

Gate: users can select the mode, understand its options, edit all output and export/share valid SVG.

## Phase 6 — performance, WASM and compatibility

- [ ] Instrument source analysis, segmentation, gradient fitting, quantization, tracing, assembly and post-processing separately.
- [ ] Bound candidate regions, samples, masks, memory and processing time.
- [ ] Avoid full-canvas allocations per region; reuse bounded cropped buffers where correct.
- [ ] Verify cancellation and stale-worker protections.
- [ ] Prove deterministic output on repeated native and WASM runs.
- [ ] Test browser Worker and no-Worker paths; compare SVG and raster renders.
- [ ] Run core/API/CLI/MCP/browser tests and warnings-denied Clippy.
- [ ] Benchmark supported browsers and a low-memory/mobile profile where available.
- [ ] Add no SIMD or new dependencies without an end-to-end measured gain and stable WASM fallback.

Gate: native and browser outputs agree within declared tolerances and resource limits.

## Phase 7 — acceptance, docs and PR proposal

- [ ] Complete the full fixture/corpus matrix in VALIDATION.md.
- [ ] Inspect renders at 100%, high zoom and small display scales.
- [ ] Validate in FireCraft: import, rendering, layer selection and actual gradient/object editing.
- [ ] Verify exact-byte sharing and receiver-side visual rendering; byte transport alone is not acceptance.
- [ ] Update docs/architecture.md, docs/api.md, root README and Wiki only after behavior is implemented and validated.
- [ ] Record evidence, benchmark CSVs, exact commands, known failures and limitations.
- [ ] Provide a concise PR-ready summary. Do not merge or release.

Gate: critical validations pass, limitations are explicit and the mode remains experimental pending product acceptance.

## Suggested code ownership

- Core: crates/core/src/settings.rs, preprocess.rs, gradient.rs, trace.rs plus a focused layered-region module as appropriate.
- Web: crates/web/src/main.rs tracer state/options, serialization/restore/reset, worker routing and contextual controls.
- Shared interfaces: crates/server, crates/cli and crates/mcp use the same core engine; do not duplicate algorithms.
- Tests: focused Rust fixtures, benchmark corpus and browser E2E; add FireCraft receiver acceptance where feasible.

## Risks to resolve early

- Verify exact Stacked API/semantics in the pinned vtracer 1.0 dependency and Cargo.lock.
- Existing region-gradient fitting is bounding-box based and insufficient.
- Existing whole-image gradient early returns must remain for old tracers but be bypassed in Layered Color.
- Existing region-gradient gating skips the pass when an SVG already contains a gradient; replace it with a true multi-gradient per-object system.
- Logical color grouping must not reorder SVG painter operations.
- Path-mask sampling must account for transforms, holes and fill-rule.
- Thresholds must be calibrated from deterministic fixtures and the pinned corpus; do not select arbitrary defaults.
