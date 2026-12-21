# Vector Polish — research notes and technical references

## 1. Research conclusion

The strongest first implementation is deterministic geometry processing, not a VAE.

A generic VAE reconstructs a learned image representation; it does not inherently know how a vector artist chooses anchor points, distinguishes cusps from smooth joints, preserves holes or keeps adjacent fills edge-matched. Those are explicit geometric constraints and can be implemented and tested without a learned model.

A learned component could be explored later for semantic segmentation or suggestion of intended shape structure, but it should propose information to the geometry engine, not write unvalidated SVG paths.

## 2. Curve fitting

### Schneider adaptive cubic Bézier fitting

Philip J. Schneider, “An Algorithm for Automatically Fitting Digitized Curves,” *Graphics Gems* (1990), pp. 612–626.

- Paper: https://lhf.impa.br/cursos/tmg/Schneider-1990.pdf
- Reference implementation: https://github.com/erich666/GraphicsGems/blob/master/gems/FitCurves.c

The algorithm fits a piecewise cubic Bézier representation to digitized points. It initializes parameters using chord length, estimates control handles, measures maximum deviation, attempts reparameterization, and recursively splits at high-error points. It targets geometric (G1) continuity, which is useful for vector contours where tangent direction should be continuous but parameterization speed need not be.

**Recommendation:** use this as the initial curve-fitting design/reference. Do not blindly copy the sample implementation: audit numerical stability, recursion limits, degenerate tangents, repeated points and the license/provenance of any port. Adapt it to work between fixed corner/topology anchors.

## 3. Existing tracer behavior and reuse

### Potrace

Peter Selinger, “Potrace: a polygon-based tracing algorithm” (2003):
https://potrace.sourceforge.net/potrace.pdf

Potrace converts bitmap contours to vector outlines using a polygon-based tracing process and curve optimization. It already has mechanisms for speck filtering and curve optimization. Therefore:
- measure Potrace settings before adding duplicate stages;
- tune `opttolerance`, `alphamax`, `turdsize` and curve-optimization defaults only where the result is proven better;
- do not mistake tracer output settings for a complete post-trace optimizer.

### VTracer

Official project: https://github.com/visioncortex/vtracer  
Algorithm documentation: https://www.visioncortex.org/vtracer-docs/

VTracer describes a staged approach: cluster pixels, trace cluster boundaries into paths, simplify paths into polygons, then smooth/fit curves. The current repository already calls VTracer in spline mode. New work should measure the segments VTracer emits and optimize them only where the current fitting stage leaves redundant geometry.

VTracer 1.x documentation also describes separable segmentation and finishing stages, presets, cutout/stacked hierarchy, spline/polygon modes and optimization settings. Inspect the exact version/API pinned in Cargo.lock before depending on newer APIs or behavior.

**Recommendation:** maintain both backends. Potrace and VTracer have different strengths; Vector Polish should operate on normalized output rather than bind itself to one tracer.

## 4. SVG path correctness and fills

### SVG 2 paths

W3C SVG 2 Paths:
https://www.w3.org/TR/SVG/latest/paths.html

W3C SVG 2 implementation notes, including elliptical arc endpoint-to-center conversion:
https://www.w3.org/TR/SVG/implnote.html#ArcImplementationNotes

W3C SVG path chapter:
https://www.w3.org/TR/SVG2/paths.html

The `A/a` elliptical arc command is not a straight line. It encodes radii, x-axis rotation, large-arc flag, sweep flag and an endpoint. The current internal parser's conversion of arcs to a line-to-endpoint is not suitable for geometry optimization. Correct conversion must follow the W3C endpoint/center procedure, including radii correction and degenerate cases.

The SVG fill rule matters. W3C description:
https://www.w3.org/TR/SVG/latest/painting.html#FillRuleProperty

A path can contain multiple subpaths and holes. Winding direction and the selected fill rule affect which areas are filled. Optimizers must preserve those semantics.

## 5. Polygon simplification and topology

### Douglas–Peucker versus area-based methods

Douglas–Peucker is useful for reducing a polyline to a smaller set of points within a distance tolerance, but unconstrained simplification can create invalid polygon geometry or destroy narrow structures. Area-based methods such as Visvalingam–Whyatt remove low-effective-area vertices and can preserve a more natural distribution of bends, but topology still needs validation.

References:
- Esri overview of Douglas–Peucker, Wang–Müller and Visvalingam–Whyatt: https://doc.esri.com/en/arcgis-pro/latest/tool-reference/cartography/how-simplify-line-works.html
- Esri polygon simplification algorithms: https://doc.esri.com/en/arcgis-pro/latest/tool-reference/cartography/simplify-polygon.html

Use these as candidates for contour preprocessing/measurement, not as replacements for cubic fitting.

### Topology-preserving simplification

PostGIS documents that `ST_SimplifyPreserveTopology` preserves polygon ring count and avoids ring crossings for valid input, but explicitly does **not** preserve boundaries shared between polygons:
https://postgis.net/docs/ST_SimplifyPreserveTopology.html

### Shared coverage boundaries

PostGIS `ST_CoverageSimplify` is the important reference for multilayer artwork. It simplifies a set of adjacent polygons while maintaining a valid coverage and edge-matched shared boundaries. It uses a variant of Visvalingam–Whyatt and requires valid input coverage:
https://postgis.net/docs/ST_CoverageSimplify.html

**Recommendation:** use the principle, not necessarily the PostGIS implementation. img2svg needs an in-Rust region-adjacency/shared-boundary solution. Independent simplification of each color region is specifically what must be avoided.

## 6. Primitive recognition and symmetry

Primitive recognition (line, circle, ellipse, rectangle, rounded rectangle) is a useful optional optimization for logo/icon artwork. It should be residual-driven: replace the contour only when the candidate primitive remains within the documented contour error and preserves all protected landmarks.

Symmetry correction is more subjective. Detecting approximate symmetry does not prove that the source intended symmetry. Keep correction opt-in or limited to a conservative profile with a strict displacement cap.

The implementation agent should compare:
- primitive-fit residual against Bézier-fit residual;
- node reduction against geometric error;
- topology/negative-space preservation;
- visual balance at native and thumbnail scale.

Do not introduce a model just to infer symmetry until deterministic detection has been measured.

## 7. UI research and integration contracts

### WAI-ARIA menu button

W3C WAI-ARIA Authoring Practices, Menu Button Pattern:
https://www.w3.org/WAI/ARIA/apg/patterns/menu-button/

A menu button implies keyboard behavior and managed focus. If implementing `role="menu"`, implement the full interaction pattern. Otherwise use a simpler disclosure/popover with normal buttons and avoid claiming menu semantics that are not implemented.

### Clipboard

MDN Clipboard API:
https://developer.mozilla.org/en-US/docs/Web/API/Clipboard_API

MDN `Clipboard.writeText()`:
https://developer.mozilla.org/en-US/docs/Web/API/Clipboard/writeText

Clipboard writes are asynchronous and require a secure context; success should be announced only after the returned promise resolves. Failure/permission denial must be surfaced. This app is deployed on HTTPS, but local origins and browser permission settings still need testing.

### FireCraft cross-app import

FireCraft source:
https://github.com/aliasfoxkde/FireCraft/blob/main/app/src/external_import.rs

FireCraft release documentation:
https://github.com/aliasfoxkde/FireCraft/blob/main/docs/releases/v0.4.7.md

The FireCraft side documents:
- hash import with `#import-svg=` or `#import-svg-b64=`;
- a version-1 `postMessage` flow using `firecraft:ready`, `firecraft:import`, `firecraft:imported`;
- import accepted from the expected opener/origin relationship;
- maximum external import payload of 16 MiB.

img2svg's `open_in_firecraft()` has its own compact direct-hash threshold (500,000 bytes) and a larger-message bridge path. Keep these two limits conceptually distinct. Test protocol compatibility against FireCraft's current source before changing names, origin, payload or sequence.

## 8. Why not a VAE first?

A VAE is a trained encoder/decoder. It can be useful for learned reconstruction or denoising, but a generic VAE does not guarantee:
- fewer SVG anchors;
- fewer Bézier segments;
- preserved corners;
- exact color-region adjacency;
- no new holes or self-intersections;
- editable SVG structure;
- repeatable, bounded geometry deviation.

A vector-specific learned model would need paired examples of raster inputs and professionally cleaned SVGs and an objective that evaluates geometry, topology and style. Building a deterministic evaluator first will make any future model measurable.

## 9. Research decision table

| Candidate | Use now? | Reason |
|---|---|---|
| Schneider cubic fitting | Yes | Directly addresses noisy contour-to-curve fitting |
| Adaptive flattening | Yes | Needed for stable measurements and topology checks |
| RDP | Limited | Useful for polyline runs, insufficient for cubic-heavy paths |
| Visvalingam–Whyatt | Evaluate | Potential anchor prefilter; still requires topology guards |
| Shared-boundary/coverage simplification | Yes, staged | Essential for multilayer color artwork |
| Primitive fitting | Later / conservative | Useful for logos, but risks over-regularizing |
| Symmetry correction | Optional later | Risk of changing intentional asymmetric artwork |
| VAE / learned model | No, not initial scope | No demonstrated need; does not solve geometry invariants by itself |

