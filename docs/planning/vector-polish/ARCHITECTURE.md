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

## 2. Current baseline (verified during planning)

Repository: `aliasfoxkde/img2svg`, branch base `main`, planning snapshot 2026-12-21.

- `crates/core/src/preprocess.rs`: grayscale, input adjustments, Gaussian blur, resize, palette generation, pixel assignment and prepared layers.
- Web tracing and auto-profiling cap normalized input pixels to a 700 px longest edge, preserving the uploaded blob for lossless original download. Settings auto-remove an edge background only when the source is opaque and the border is nearly uniform with at least 98% matching samples; users retain a manual override.
- `crates/core/src/trace.rs`: VTracer integration. Current configuration uses `FitMode::Spline`, color clustering and cutout hierarchy.
- `crates/web/src/main.rs::trace_with_potrace()`: Potrace invoked through the browser WASM bridge for one mask per color.
- `crates/core/src/svg.rs`: SVG path tokenization/parsing, transforms, cleanup, fill mapping and path post-processing.
- `crates/web/src/main.rs`: live edit pipeline invokes `clean_paths()` and `post_process_paths()` before applying color/layer edits.
- `crates/web/styles.css`: export controls. Current `.export-grid` is four columns and `.export-tile` has 10px 8px padding.
- `crates/web/src/main.rs`: existing `copy_to_clipboard()`, `compact_svg_for_share_link()`, `open_in_firecraft()` and Share section.
- `crates/core/src/export.rs`: CSS/HTML export currently accepts only a single linear/radial gradient via `simple_gradient()`.

This snapshot is subject to change. Read source before editing.

## 3. Current limitations to fix

### 3.1 Bézier-aware simplification gap

`simplify_segments()` uses RDP on straight-line runs. Cubic segments are retained as-is. `smooth_segments()` rounds line runs but passes existing cubic geometry through. Since both Potrace and VTracer can emit cubic curves, the current UI controls are not a robust path optimizer.

### 3.2 Arc parsing defect

The internal path parser currently handles `A/a` by emitting a line to the endpoint. This changes an elliptical arc into its chord. Do not build a general geometry pipeline on top of this behavior. Fix arcs using W3C SVG endpoint-to-center conversion and a bounded cubic approximation, or add a first-class Arc segment and ensure downstream code handles it.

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

- **Direct hash link:** portable URL containing the SVG payload; suitable for Copy Link, QR and native Share when under the 500,000-byte img2svg policy and accepted by the QR encoder.
- **Open in FireCraft bridge:** current-window handoff using a popup/opener and version-1 `postMessage`; suitable for larger data when initiated from img2svg, but not a QR destination.
- **QR:** encodes the direct hash link, not the raw SVG and not the opener-dependent bridge. It has a much smaller independent capacity limit.
- **Device Share:** shares the direct hash URL. It is a progressive browser feature and must have a clear unsupported/cancel/error path.

Do not attempt to extend a FireCraft hash URL to the bridge's 16 MiB ceiling. These contracts have different failure modes and browser constraints.

### 9.2 Lossless payload rules

The default link builder must preserve the current final SVG geometry. `minify_svg()` may be used only after regression tests prove it preserves render/geometry semantics for the app's output format. Do not call `clean_paths()` with smoothing or non-zero simplification as a hidden size reduction. If exact output cannot fit, return a typed error and keep Open in FireCraft/Download as alternatives.

### 9.3 Data URI output

Copy CSS/HTML snippets use base64 data URIs for the complete final SVG. The downloadable CSS/HTML export tile behavior remains separate and gradient-only unless separately expanded. Use a fixed CSS class, sanitized/escaped HTML alt text, validated positive dimensions/aspect ratio, and no external resources.

## 10. Current source audit notes (re-verify before implementation)

- The inspected `crates/web/src/main.rs` was 3,170 lines and contained inline Share, Copy Link and native Share handling. Extract only the sharing logic needed for testability; do not turn this feature into a broad UI rewrite.
- The current Share fallback may point at the generic img2svg landing page when no FireCraft direct URL can be built. Replace this with an explicit unavailable outcome.
- The current `share_link()` handles only the fulfilled Web Share promise. Add explicit unsupported, cancelled and rejected behavior.
- The current share compaction path includes calls to `clean_paths()` with smoothing/simplification enabled. Make the default payload lossless.
- Current `A/a` path parsing resolves to a line segment, and current cubic area estimation uses endpoint samples. Both are prerequisites/risks for the geometry workstream.
- Current export CSS/HTML support is a simple-gradient-only helper; do not conflate it with the new Copy CSS/HTML data-URI actions.
- Current CSS export grid uses four columns and large padding; repeated share button rules exist. Consolidate only rules involved in the redesign.

The exact source state, code paths and line numbers may change as upstream work lands. VP-000 requires re-verification.

