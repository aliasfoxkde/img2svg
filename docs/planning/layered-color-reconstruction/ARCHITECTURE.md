# Layered Color Reconstruction — architecture

Status: implementation plan only; production behavior is unchanged.
Branch: feat/layered-color-reconstruction
Baseline: main at f5151ba486f4907a0a8a86f75c9c8ada6fb046ba (v0.6.0)

## 1. Goal and contract

Add a third selectable tracer, **Layered Color · experimental**, that reconstructs meaningful color regions instead of tracing each quantized gradient shade as a separate color.

Target output:
- One logical layer per meaningful solid/base color.
- Multiple independently editable region paths within each logical color layer.
- Gradient-filled vector regions where source pixels show a coherent gradient within a shape.
- Multiple independent gradients in one SVG, including different directions/types.
- Flat-color and gradient-filled regions coexisting.
- Stable IDs, correct transparency, holes, boundaries and original painter's order.
- Fewer artificial color bands and fewer unnecessary vector segments.

The implementation must be deterministic, local, Rust/WASM-compatible and shared by browser, API, CLI and MCP. No cloud processing, upload or AI inference is needed for the first version.

## 2. User-facing behavior

Add a third entry to the Tracer selector in crates/web/src/main.rs:

1. Potrace — existing layered binary-mask tracing.
2. VTracer — existing smooth color-region tracing.
3. Layered Color — experimental region reconstruction, logical color layers and per-region gradient detection.

Do not silently change the default tracer for existing users. Do not route this new enum variant through VTracer accidentally.

When Layered Color is selected:
- Reuse Color Layers, Resolution, Smoothing, Simplify, Minimum Area, Palette Mode and existing Gradient controls where their semantics apply.
- Gradient mode Auto means detect gradients independently within candidate regions, not across the entire document.
- Off disables gradient fitting but retains the new region reconstruction.
- Linear, Radial, Mesh and Averaged constrain fitting per candidate region; none should replace the whole document with one gradient.
- Gradient stops are properties of a gradient fill, not extra palette colors and not extra solid color layers.
- Show only useful Layered Color-specific controls in a collapsed advanced section.
- Candidate controls, subject to measurement: Edge Preservation / Segmentation Sensitivity, Minimum Region Size, Gradient Confidence.
- Explain in the UI that gradient detection is per region in this mode. Preserve legacy whole-image behavior for the existing tracers unless separately approved.

## 3. Verified current implementation findings

These are source-level findings from the recorded main baseline:

- Tracer is an enum with Potrace and Vtracer in crates/core/src/settings.rs.
- Tracer selector and settings conversion/restore paths are in crates/web/src/main.rs.
- The browser worker enters trace_image() in crates/web/src/main.rs. It explicitly handles Potrace; all other values currently reach img2svg_core::vectorize(), which is the VTracer path. Add an explicit LayeredColor branch.
- The Potrace web path is trace_with_potrace() in crates/web/src/main.rs. It calls preprocess::prepare_layers() and returns prepared.gradient immediately if the whole image is classified as one gradient.
- The core VTracer path is crates/core/src/trace.rs. Its config currently hard-codes vtracer::Hierarchical::Cutout.
- The whole-image gradient detector is in crates/core/src/gradient.rs. It analyzes a single image-sized sample set and returns one Gradient.
- preprocess::prepare() and preprocess::prepare_layers() attach that document-level gradient to Prepared outputs.
- The browser's later region-gradient pass is gated by region_gradients and by checks that the SVG does not already contain linear/radial gradients. Therefore a document gradient prevents this pass from adding more local gradients.
- gradient::apply_region_gradients() is only a prototype. It scans path tags, uses the path bounding rectangle for sampling, tests a limited set of linear directions, uses three stops and fixed thresholds. It does not strictly mask samples to the filled geometry, reliably split disconnected components in compound paths, or fit independent radial/mesh models per region.
- VTracer is currently fixed to Cutout. The existing output-quality contract already records Stacked versus Cutout as an open decision.
- Potrace already creates binary masks per palette color in the browser. Current output does not yet provide a complete semantic logical-layer model.
- Settings are shared by browser, API, CLI and MCP. New fields need serde defaults, clamping and backwards-compatibility tests.
- docs/planning/vector-polish/OUTPUT-QUALITY.md requires stable IDs, editable paths, painter's-order preservation and safe grouping.

Re-check the actual checkout before implementation because source locations and line numbers can move.

## 4. Core concepts: regions are not palette entries

Use these terms consistently:

- Palette color: a representative solid color after quantization.
- Region: a connected, bounded area of artwork with a coherent fill.
- Region component: one connected vector component, potentially containing holes.
- Gradient region: one region whose interior pixels are explained by a supported smooth gradient.
- Logical color layer: an editable collection of objects associated with one meaningful solid/base color. It need not be one contiguous SVG group if grouping would alter painter's order.
- Gradient definition: SVG paint in defs; it is not a color layer and its stops are not palette colors.

A gradient-filled region must remain one region object (or the smallest number of paths needed for topology), not many flat-color bands. Derive a deterministic representative/base color for its logical layer membership, such as a robust center/median sample or stable palette association. The actual object fill remains the gradient.

## 5. Target pipeline

Put the experimental pipeline in a cohesive core module, for example crates/core/src/layered.rs. Keep reusable primitives in existing modules.

### Stage A — source preparation
- Reuse established decoding, orientation, alpha, resize, checked-dimension and memory-limit behavior.
- Preserve source RGBA for region analysis and output comparison.
- Treat fully transparent pixels as outside all region masks; handle partial alpha consistently.
- Use a consistent sample color space and perceptual distance for segmentation/palette decisions.
- Keep native and browser preprocessing aligned.

### Stage B — edge-aware region proposals

Build a deterministic region map from the source before final palette assignment. It must distinguish hard object boundaries from gradual color change within one shape.

Evaluate, rather than assume, the best method:
- Existing VTracer/visioncortex region output in Stacked mode, plus connected-component extraction.
- Edge-aware over-segmentation followed by region-adjacency merging.
- Deterministic seeded region growing or watershed-style segmentation guided by a perceptual edge map.

Choose the smallest approach that passes the fixture corpus and works on Rust stable and WASM.

Requirements:
- Strong outlines and true object boundaries separate regions.
- Smooth gradients inside a bounded shape remain one candidate region.
- Disconnected objects with the same color remain separate components.
- Preserve holes, transparency, narrow necks and important small details.
- Antialiasing does not create a flood of one-pixel regions.
- Bound region count, samples and temporary memory; coarsen or fail clearly on pathological input.
- Do not use a global uniform-color assumption.

A coarse palette alone is not a region map: a continuous gradient becomes many adjacent shade bins, which is the problem this mode must solve.

### Stage C — gradient detection before quantization

This ordering is essential.

1. Propose candidate regions from the original/edge-preserving source.
2. For each region above a configurable size threshold, create a geometry-aware mask/sample predicate.
3. Exclude transparent pixels, pixels outside the region and optionally a narrow antialiased boundary band.
4. Fit linear, radial and supported 2D mesh models using samples inside that region only.
5. Score fits using explained variance, residual/error, spatial coherence, boundary evidence, color spread and sample coverage.
6. Accept only confident, deterministic fits.
7. Mark accepted regions as one gradient object and exclude their pixels from the flat-color palette histogram/assignment. This prevents gradient shades becoming extra solid layers.
8. Quantize and trace the remaining pixels as flat-color regions.
9. If fit confidence is low, use normal flat tracing. Never infer a gradient from bounding-box color variance alone.

A small gradient can be valid even when the overall document is edge-heavy. Whole-document edge density must not veto every local region.

### Stage D — region-local gradient fitting

Refactor or extend crates/core/src/gradient.rs so document-level detection and region-level detection are separate APIs with explicit scope.

Support:
- Linear gradients with locally fitted direction, endpoints and stops.
- Radial gradients with locally fitted center/radius and stops.
- 2D mesh gradients, or a clearly documented mesh approximation where quality justifies it.
- Averaged/stylized fitting only when explicitly selected.
- Multiple independent gradients in one document, including different kinds, directions and stop counts.

The fit uses source-image coordinates. Emit unique deterministic IDs and use gradientUnits="userSpaceOnUse" where appropriate.

The vector region path itself bounds the gradient. Do not draw a rectangular gradient over the document and do not embed a raster image.

A bounding-box-only sampler is insufficient for concave, nonrectangular, holed or overlapping objects. Evaluate the existing resvg/usvg stack for cropped coverage masks or implement a tested path-aware sampler. Avoid allocating a full-canvas mask per path; use bounded crops/reusable buffers.

Low-confidence fits remain solid fills.

### Stage E — flat-color reconstruction and geometry

- Quantize only pixels not claimed by accepted gradient regions.
- Reuse current palette/quantizer machinery; do not change the default quantizer as part of this feature.
- Consolidate adjacent same-color pixels into meaningful connected regions.
- Keep disconnected shapes independently editable.
- Reuse Simplify/Minimum Area semantics without deleting meaningful small details, outlines or holes.
- Compare VTracer Stacked, Potrace masks and hybrid tracing on identical fixtures.
- Simplify after region extraction with protected anchors and bounded geometric error.
- Preserve corners, cusps, thin strokes, holes, narrow necks, winding, fill-rule, alpha, stroke semantics and transforms.
- Apply controlled overlap only when a measured seam defect requires it; do not expand the outer silhouette.

Do not rewrite Potrace or VTracer.

### Stage F — SVG assembly and logical layers

Use ordinary SVG groups and editable path objects with deterministic IDs and minimal metadata.

Conceptual structure:

~~~xml
<svg ...>
  <defs>
    <linearGradient id="region-gradient-0001" ...>...</linearGradient>
    <radialGradient id="region-gradient-0002" ...>...</radialGradient>
  </defs>
  <g id="color-layer-0001" data-layer-label="Blue" data-layer-color="#245bd4">
    <path id="region-0001" d="..." fill="#245bd4"/>
    <path id="region-0002" d="..." fill="url(#region-gradient-0001)"/>
  </g>
</svg>
~~~

Constraints:
- This is an intent example, not a requirement to copy the exact XML.
- Keep paths independently editable by default. Do not merge all same-color paths into one compound path.
- A gradient region can belong to a logical base-color layer; gradient stops do not create layers.
- IDs must be deterministic, unique and collision-free across defs, groups and paths.
- Gradient IDs must be unique even when multiple gradients share a type.
- Preserve original painter's order. SVG groups paint as a unit; regrouping interleaved red/blue/red objects can change occlusion. Group only safe contiguous runs or retain shared logical-layer metadata on ordered objects. Never move objects merely to put all same-fill paths together.
- If one logical color has several paint-order runs, represent that logical membership without unsafe physical reordering.
- Preserve holes/fill-rule and keep SVG metadata minimal and safely ignorable.
- No raster embedding, unsupported filters or document-wide gradient rectangles.

### Stage G — editing semantics

- The existing color-layer editor must understand the new logical groups and gradient-filled objects.
- Recoloring a solid logical layer must not flatten or destroy gradient definitions.
- Hiding, deleting, merging and reordering must preserve painter's order and gradient references.
- Gradient objects remain editable and IDs/references survive SVG rebuilds, export and minification.
- If the current editor cannot represent a non-contiguous logical layer safely, expose linked ordered runs rather than falsifying the SVG structure.
- Verify FireCraft import/rendering and actual edits. Exact-byte share transport alone is not visual acceptance.

### Stage H — legacy and shared interfaces

- Add a serde-compatible Tracer variant, proposed Rust name LayeredColor and serialized value layered_color.
- Update exhaustive enum matches, profile logic, UI controls, settings restore/reset/presets and worker routing.
- Keep existing Potrace and VTracer behavior stable on the current corpus, except separately approved fixes.
- API, CLI and MCP should call the same core implementation through shared Settings; do not duplicate algorithms.
- Keep the legacy Node/Sharp dashboard out of scope unless a supported-surface audit explicitly requires parity.

## 6. Settings and UI

Reuse these existing fields first:
- quantize_k / Color Layers controls solid palette complexity; gradient stops are separate.
- resolution controls working size.
- smoothing, simplify, cleanup and min_area control existing cleanup.
- palette_mode and quantizer control palette behavior.
- gradient_mode, gradient_stops, gradient_angle, gradient_softness and gradient_complexity guide per-region fits in this mode.
- region_gradients must have a clear, non-conflicting role; do not stack the existing bounding-box heuristic on top of the new engine.

Possible new serde-defaulted fields, only if needed by measured results:
- layered_edge_sensitivity: influence of edges on region splitting.
- layered_min_region_area: minimum candidate region size, ideally scale-aware/normalized.
- layered_gradient_confidence: minimum acceptable fit confidence.

Do not add every candidate by default. Keep the smallest useful control set. Every new field needs serde defaults, clamps, round-trip and legacy JSON tests. Keep Settings defaults unchanged for existing tracers.

Show contextual controls only while Layered Color is selected. Use a compact collapsed Region Reconstruction / Gradient Regions section. Explain that gradient stops do not count as colors. Preserve responsive layout, accessibility, reset behavior, settings persistence and sample settings.

## 7. Non-goals

- Replacing Potrace or VTracer.
- Making Layered Color the default before validation.
- AI segmentation, remote inference or uploads.
- Forcing photographs into a small palette and claiming fidelity.
- Replacing several region gradients with one document gradient.
- Flattening gradient regions into hundreds of solid colors.
- Arbitrary same-fill path merging.
- Unrelated UI redesign, sharing/export rewrite or deployment changes.
- Publishing the experimental build.

## 8. Existing docs to preserve

- docs/architecture.md — current data flow and crate boundaries.
- docs/planning/vector-polish/OUTPUT-QUALITY.md — editable SVG, paint order and grouping contract.
- docs/planning/vector-polish/VALIDATION.md — quality and topology requirements.
- docs/planning/vector-polish/ROADMAP.md — broader quality roadmap.
- docs/IMPLEMENTATION-TRACKER.md — current baseline and outstanding checks.
- docs/api.md — shared API/CLI/MCP settings contracts.
