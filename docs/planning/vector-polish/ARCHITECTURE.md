# Vector Polish — architecture and implementation contracts

## 1. Target pipeline

```text
Raster
  -> decode / normalize
  -> profile + preprocessing
  -> palette / labeled regions
  -> Potrace OR VTracer
  -> normalized path model
  -> Vector Polish
       -> geometry classification
       -> adaptive curve fitting
       -> curve reduction
       -> topology and region validation
       -> shared-boundary reconciliation
  -> base SVG + optional polished SVG
  -> layer/color edits
  -> preview / exports / FireCraft handoff
```

Vector Polish is a deterministic Rust core stage. It does not replace tracing and does not require a neural model.

## 2. Original baseline notes (historical; current state is in CURRENT-STATE-AUDIT-2026-12-23.md)

Repository: `aliasfoxkde/img2svg`, branch base `main`, planning snapshot 2026-12-21.

- `crates/core/src/preprocess.rs`: grayscale, input adjustments, Gaussian blur, resize, palette generation, pixel assignment and prepared layers.
- The original planning snapshot described a 700 px longest-edge cap. Current source now defaults to 700 px, allows a manual maximum of 1,500 px, and auto profiles remain around 500–700 px. Preserve the original uploaded blob for lossless original download.
- `crates/core/src/trace.rs`: VTracer integration. Current configuration uses `FitMode::Spline`, color clustering and cutout hierarchy.
- `crates/web/src/main.rs::trace_with_potrace()`: Potrace invoked through the browser WASM bridge for one mask per color.
- `crates/core/src/svg.rs`: SVG path tokenization/parsing, transforms, cleanup, fill mapping and path post-processing.
- `crates/web/src/main.rs`: live edit pipeline invokes `clean_paths()` and `post_process_paths()` before applying color/layer edits.
- `crates/web/styles.css`: export controls. Current `.export-grid` is four columns and `.export-tile` has 10px 8px padding.
- `crates/web/src/share.rs`: canonical direct URL, CSS/HTML snippets, QR rendering and typed size errors. `crates/web/src/main.rs` owns clipboard/browser APIs, Share UI and `open_in_firecraft()`.
- `crates/core/src/export.rs`: CSS/HTML export currently accepts only a single linear/radial gradient via `simple_gradient()`.

This snapshot is subject to change. Read source before editing.

## 3. Current limitations to fix

### 3.1 Bézier-aware simplification gap

`simplify_segments()` uses RDP on straight-line runs. Cubic segments are retained as-is. `smooth_segments()` rounds line runs but passes existing cubic geometry through. Since both Potrace and VTracer can emit cubic curves, the current UI controls are not a robust path optimizer.

### 3.2 Arc parsing status

The earlier chord-conversion defect is fixed in the current source. The parser now uses SVG endpoint-to-center ellipse conversion and emits cubic segments. Retain the implementation and broaden tests for flag combinations, rotation, radii correction, zero radii, equal endpoints, relative arcs and transforms before claiming full arc fidelity.

### 3.3 Area estimate defect

Small-subpath cleanup estimates area from segment endpoints. Cubic control geometry is ignored, producing inaccurate area values. Use adaptive flattening or analytic cubic area and keep open paths separate from closed filled contours.

### 3.4 Region and fill invariants

- A contour is not just an unordered list of anchors. It has direction, open/closed state, containment and fill meaning.
- Preserve subpath boundaries, winding, `fill-rule`, holes and layer order.
- Do not treat every subpath as an independent positive filled polygon.
- Do not merge paths solely because they share a fill; SVG compositing and path overlap can change appearance.
- Avoid independent adjacent-region optimization that creates gaps or unintended overlap.

### 3.5 Existing settings ambiguity

- `Settings.simplify` controls tracer speck filtering/turdsize (default 10 and exposed under collapsed Optional parameters); it is not the UI post-trace RDP tolerance. Compare 10 against lower values on a visual corpus before asserting that the speed gain is quality-neutral.
- UI post-simplification currently uses a numeric slider mapped to a fixed multiplier (`0.35`); make units/tolerance scale-aware and clear.
- The `Quantizer` enum is present in settings/UI state, but the observed palette generation call chain did not pass it to `palette_for()`. Verify current code and either implement the selected algorithm or make the unavailable option truthful.

## 4. Module/API shape

Place independently testable logic in `crates/core`. Prefer `crates/core/src/vector_polish/` with a small initial module set:

- `model.rs`: normalized segment/subpath/contour representation, anchors and metadata.
- `flatten.rs`: adaptive flattening and bounded-error measurements.
- `corners.rs`: corner/cusp/inflection/smooth-joint classification.
- `fit.rs`: piecewise cubic curve fitting and reparameterization.
- `topology.rs`: contour validation, containment, intersections and hole preservation.
- `regions.rs`: adjacency graph and canonical shared-boundary representation.
- `pipeline.rs`: deterministic stage orchestration, options and metrics.

Do not create speculative modules before their implementation is needed. The public API should be small, typed, deterministic and testable without the browser.

Possible interface (adapt to repository conventions):

```rust
pub struct PolishOptions {
    pub enabled: bool,
    pub profile: PolishProfile,
    pub tolerance: f64,
    pub preserve_corners: bool,
    pub preserve_topology: bool,
}

pub struct PolishReport {
    pub input_segments: usize,
    pub output_segments: usize,
    pub max_deviation: f64,
    pub topology_changed: bool,
    pub skipped_subpaths: usize,
}

pub fn polish_svg(
    svg: &str,
    options: &PolishOptions,
) -> Result<(String, PolishReport)>;
```

This is illustrative, not a mandated API. Prefer existing project error/result/settings patterns.

## 5. Required geometry invariants

1. **Bounded deviation:** every accepted fit remains within a document-space error tolerance against the source contour, measured in both directions.
2. **Corner preservation:** protected corners and endpoints remain fixed within tolerance. Smooth tangent continuity is applied only to smooth joints.
3. **Topology preservation:** no new self-intersections, hole loss, hole creation, connected-component merge/split, or collapsed neck without explicit profile permission and validation.
4. **Region consistency:** shared color-region edges are represented consistently or the optimizer skips them.
5. **Fill preservation:** retain fill-rule, winding semantics, clipping/masking contract and path ordering.
6. **Determinism:** same input/options yields identical geometry and report.
7. **Safe fallback:** unsupported/malformed paths remain unmodified or cause a controlled error; never corrupt the SVG.
8. **Reversibility:** polished output is derived from the original trace, not from a previously polished output.

## 6. Geometry algorithm

### 6.1 Normalize and measure

- Parse supported path commands to absolute segments while retaining open/closed state and all relevant metadata.
- Establish document-space tolerance from viewBox dimensions, not a fixed physical-pixel constant.
- Adaptive-flatten curves only for error measurement/intersection tests. Do not make flattened polylines the final output unless the selected profile is explicitly polygonal.
- Use a symmetric sampled boundary distance: source-to-fit and fit-to-source. Record max and percentile error. Include a conservative numerical epsilon.

### 6.2 Classify landmarks

Protect:
- open endpoints;
- corners and cusps;
- inflection points;
- narrow necks and near-tangent contacts;
- points required to keep holes, connected components or region adjacency;
- intersections and contour junctions.

Use multiple signals (turning angle, tangent delta, curvature change, neighborhood scale) rather than a single global angle threshold. Raster traces contain stair-step corners that should not all be protected.

### 6.3 Fit Béziers

Start with Schneider's adaptive cubic Bézier fitting:
- endpoint tangent estimation;
- chord-length parameterization;
- least-squares control-handle estimation;
- maximum fit-error evaluation;
- iterative reparameterization;
- split at maximum-error point and recurse;
- stop at protected corners or error threshold.

Use G1 continuity where the shape is genuinely smooth; do not enforce it at intentional corners. Reject fitted geometry that violates error or topology limits.

### 6.4 Reduce existing cubic chains

- Merge two or more cubics only when a single line/cubic replacement meets tolerance.
- Remove zero-length and redundant segments.
- Collapse nearly collinear cubics to a line only when control-handle deviation is below tolerance.
- Preserve inflections, cusp/loop structure and direction.
- Never smooth simply because the path has many nodes.

### 6.5 Topology and shared boundaries

A set of adjacent color regions is a polygonal coverage problem, not a set of unrelated paths. Build a region adjacency structure and find common boundaries. Where safe, optimize one canonical shared curve and reference/reuse it for both neighboring regions. Otherwise, skip the shared edge optimization.

Borrow the principle of coverage simplification: adjacent regions must remain edge-matched after simplification. Generic per-polygon simplification is insufficient for this requirement.

### 6.6 Cleanup

- Distinguish open strokes from closed fill contours.
- Use accurate contour area/perimeter and minimum-width checks.
- Use region context and image profile before removing small isolated shapes.
- Preserve holes and small intentional details.
- Keep cleanup conservative by default.

## 7. Integration contract

- Keep original traced SVG in immutable `base_svg`.
- Compute polished result from `base_svg` whenever options change. Do not polish a polished result again.
- Apply color/layer edits after geometry polish or define a stable order where both can be recomputed without mutating the baseline.
- Ensure hide/recolor/merge/delete operations remain stable.
- Exports, preview, Copy SVG/CSS/HTML and FireCraft actions must all use the same selected final SVG.
- Existing API clients without new settings must deserialize safely through defaults.
- Keep WASM/browser code out of core geometry modules.

## 8. Explicit non-goals

- No mandatory VAE, LLM, diffusion or ML model.
- No hosted enhancement endpoint or image upload.
- No wholesale replacement of Potrace/VTracer.
- No arbitrary-SVG editing/optimizing promise until XML styles, transforms, clipping, filters and all fill semantics are supported.
- No default geometric symmetry correction that changes user artwork.
- No aggressive primitive snapping without corpus proof.


## 9. Share/export architecture

Keep browser-specific orchestration in `crates/web`. Add a small `crates/web/src/share.rs` (or another justified local module) for pure, testable functions:
- sanitize output basename for import/alt text;
- select the exact final edited SVG and build CSS/HTML data-URI snippets;
- losslessly minify and build the canonical FireCraft direct-import URL;
- encode the URL as QR modules and render a self-contained QR SVG;
- report typed outcomes such as invalid output, direct-link limit exceeded, QR capacity exceeded and render failure.

The Leptos view should own disclosure/dialog state and the browser APIs (clipboard, Web Share, download, focus). Keep `navigator.share()` invocation directly in the user-gesture callback. Use one URL builder for Copy FireCraft Link, QR, and native Share.

### 9.1 Transport semantics

- **Direct hash link:** portable URL containing the exact final SVG string passed to the share module; currently suitable for Copy Link and QR when the source SVG is at or below the 500,000-byte policy and the QR encoder accepts the resulting URL. The current share module does not compact/minify the string itself.
- **Open in FireCraft bridge:** current-window handoff using a popup/opener and version-1 `postMessage`; suitable for larger data when initiated from img2svg, but not a QR destination.
- **QR:** encodes the direct hash link, not the raw SVG and not the opener-dependent bridge. It has a much smaller independent capacity limit.
- **Device Share:** currently shares the direct hash URL. Add a separate File-share path for oversized direct URLs, gated by navigator.canShare({files}); this shares a file to supported OS targets and does not guarantee FireCraft as a target.

Do not attempt to extend a FireCraft hash URL to the bridge's 16 MiB ceiling. These contracts have different failure modes and browser constraints.

### 9.2 Lossless payload rules

The current share builder base64url-encodes the exact final SVG string supplied by the caller; it does not perform minification. Preserve this exact-byte contract unless a separate opt-in transformation is introduced and tested. Do not call clean_paths() with smoothing or non-zero simplification as a hidden size reduction. If the exact output cannot fit a direct URL, return a typed error and keep Open in FireCraft/Download as alternatives.

### 9.3 Data URI output

Copy CSS/HTML snippets use base64 data URIs for the complete final SVG. The downloadable CSS/HTML export tile behavior remains separate and gradient-only unless separately expanded. Use a fixed CSS class, sanitized/escaped HTML alt text, validated positive dimensions/aspect ratio, and no external resources.

## 10. Current source audit notes (re-verify before implementation)

- The audited current `crates/web/src/main.rs` is approximately 3,615 lines and still contains a substantial amount of view/state orchestration. Extract only measured, independently testable logic; avoid a broad rewrite. Extract only the sharing logic needed for testability; do not turn this feature into a broad UI rewrite.
- The current Share module returns typed direct-link size errors; Open in FireCraft uses the bridge for 500 KB–16 MiB. Share via Device remains URL-only; implement file-based native sharing as a separate task.
- The current share_link() handles native URL sharing and distinguishes cancellation/rejection; the missing capability is native SVG File sharing for oversized direct URLs.
- The current share module encodes the supplied SVG string without additional compaction. Keep payload creation byte-preserving and update stale comments that still mention compacting.
- Current `A/a` path parsing is implemented as arc-to-cubic conversion. Cubic area measurement still uses endpoints only and must be fixed before speck filtering is expanded.
- Current export CSS/HTML support is a simple-gradient-only helper; do not conflate it with the new Copy CSS/HTML data-URI actions.
- Current CSS export grid uses four columns and large padding; repeated share button rules exist. Consolidate only rules involved in the redesign.

The exact source state, code paths and line numbers may change as upstream work lands. VP-000 requires re-verification.



## 11. Current implementation and stage boundaries

The source-state snapshot and confirmed findings are maintained in [CURRENT-STATE-AUDIT-2026-12-23.md](CURRENT-STATE-AUDIT-2026-12-23.md). The user-facing output contract is [OUTPUT-QUALITY.md](OUTPUT-QUALITY.md).

Important implementation distinctions:
- Settings default resolution is 700; current UI/core maximum is 1,500. Auto profiles currently choose approximately 500–700.
- Settings.simplify is a tracer-level speck/turd filter. min_area is post-trace area filtering. post_simplify is a separate line-run RDP tolerance. Vector Polish tolerance is not yet implemented. These controls must not share ambiguous UI labels.
- Post-process precision is a correctness issue: post_process_paths currently emits updated paths through integer-unit precision whenever smoothing or simplification runs.
- quantizer is stored in Settings/UI but is not used by palette_for. Either wire a meaningful alternate algorithm or disable the option.
- Potrace seam overlap is mask-level mitigation; VTracer Cutout is a coverage/shared-edge representation. Neither is a universal fix for every visible gap.
- refresh_edits should cache geometry-derived output so color-only changes do not rerun geometry work.

## 12. SVG output structure

Use the three profiles in OUTPUT-QUALITY.md: Editable SVG (default), Optimized SVG, and Cut/Plotter SVG. The engine should first preserve trace geometry, then apply profile-specific structural/geometry transformations.

For editable output:
- maintain stable IDs, readable color labels and per-color logical membership;
- keep path objects separate by default;
- group only safe contiguous runs or retain logical color membership metadata when paint order prevents physical regrouping;
- never sort/group interleaved shapes by color unless an overlap/order check proves rendering is unchanged.

A later document-order element paints over earlier elements. Therefore layer organization is constrained by SVG compositing semantics, not just fill color.

## 13. Performance and memory boundaries

Instrument the existing pipeline before algorithm changes. Required stage boundaries:
1. source read and dimension probe;
2. decode and normalization;
3. resize/preprocessing;
4. palette/label assignment;
5. per-layer mask generation;
6. tracing;
7. path normalization and Vector Polish;
8. layer/color edits;
9. preview/export/share serialization.

Enforce resource budgets before large allocations. The 10 MB compressed upload limit is not a decoded-memory limit. Use checked dimensions and pixel arithmetic, test browser-native and JPEG XL decode paths, and apply Rust decoder limits where supported. Consider createImageBitmap resize options, but verify behavior and fidelity for each supported format/browser before depending on them.

The highest-value performance candidates are repeated RGBA copies, image-buffer conversions, per-layer mask allocation/initialization, duplicate palette/preparation work, and repeated geometry processing during color-only edits. Optimize only after stage data confirms their cost.

WASM SIMD is not automatically interchangeable with native runtime CPU dispatch. Rust documents simd128 as a compile-time/module compatibility decision without the ordinary x86-style runtime feature-detection path. If it is added, keep and test an appropriate scalar-compatible build/selection strategy.
