# Output quality and editable SVG contract

## 1. Intent

img2svg should not optimize every export for the same objective. A file intended for FireCraft/Inkscape editing has different structural requirements from a web-optimized asset or a plotter/laser cutting file.

A successful output should be evaluated on four separate dimensions:
1. **Visual fidelity:** rasterized output stays close to the source and has no holes, seams, missing islands, or color drift.
2. **Geometry quality:** lines, corners and curves have an appropriate number of meaningful anchors.
3. **Document structure:** colors, objects and logical layers are easy to identify and manipulate.
4. **Operational performance:** conversion latency, memory use and output size stay within measured budgets.

Fewer paths, fewer nodes or fewer bytes alone do not prove that the output is better.

## 2. Output profiles

### Editable SVG — default

Target: FireCraft, Inkscape and general design/editing workflows.

Requirements:
- Provide one logical color layer/group per palette color where the paint-order model permits.
- Keep separate shape/path objects inside the color group. Do not merge all same-color geometry into one compound path by default.
- Use stable deterministic IDs and readable labels; do not generate random identifiers on each export.
- Preserve holes, winding, fill-rule, transparency, strokes, gradients, and object order.
- Preserve each object's fill and stroke semantics; do not convert stroke-only line art into filled specks.
- Keep editable, bounded geometry; do not rasterize or aggressively flatten the entire artwork to save bytes.
- Store the tracer's original path geometry as the reversible source. Reprocessing should always derive from the raw trace.
- Include source/engine/profile metadata only where it helps reproducibility and does not pollute the visible document.

### Optimized SVG

Target: browser assets, embedding, lightweight delivery.

Requirements:
- Use lossless structural and syntax transformations first: whitespace/attribute formatting, redundant command removal, safe relative/absolute command conversion, compact number formatting within a declared tolerance, removal of unused definitions and metadata that is explicitly nonessential.
- Numeric rounding must be an explicit precision policy and measured against the source geometry.
- Preserve IDs and editable groups unless the caller explicitly selects a compacting preset that allows removing/renaming them.
- Do not run a generic optimizer preset blindly. SVGO's default preset includes group collapsing and path merging; these can affect editability and must be individually reviewed/enabled per profile.
- Do not optimize the FireCraft URL payload with hidden geometric changes. The share URL currently carries the exact final SVG string supplied by the web app.

### Cut / Plotter SVG

Target: vinyl cutters, laser workflows, screen printing, embroidery and coverage-based output.

Requirements:
- Prefer a coverage model in which neighboring regions share canonical boundaries and are not independently approximated.
- Define whether output geometry is stacked or non-overlapping; this is an intentional profile choice.
- Remove duplicate shared cut lines where appropriate.
- Preserve holes, winding, connected components and minimum feature widths.
- Provide a scale-aware minimum-feature threshold, not a generic “remove small areas” slider.
- Keep editable original/standard SVG available separately.

## 3. Logical color layers without changing paint order

A naive pass that gathers every red path into one g, every blue path into another, and sorts the groups by color can change the rendered result.

SVG uses a painter's model: later elements in document order paint over earlier ones. For overlapping/interleaved shapes, regrouping by color may change occlusion.

Recommended design:
1. Determine the original paint order and record it explicitly.
2. Build a color-to-object membership map without changing that order.
3. Group contiguous same-color runs where moving them together cannot change their interactions.
4. If objects of one color are separated by overlapping objects of other colors, preserve their paint positions. Use stable layer metadata/logical membership rather than unsafe physical reordering.
5. Where the target editor supports a layer hierarchy or object metadata, store a shared logical color-layer ID on each member while preserving document order.
6. Keep each path as a separate editable object by default. Offer an explicit Merge Compatible Paths command only when fills, fill-rule, opacity, clipping, transforms, overlap and paint order prove the merge safe.

Do not assume that all same-fill paths form one compound shape. Two separate same-color objects may overlap, have holes, or be interleaved with other fills. Combining them can change nonzero/evenodd filling and editing semantics.

Suggested XML shape for a *safe contiguous run*:

~~~xml
<g id="layer-ff0000" data-layer-label="Red" data-layer-color="#ff0000">
  <path id="shape-0001" d="..." fill="#ff0000"/>
  <path id="shape-0002" d="..." fill="#ff0000"/>
</g>
~~~

Use standard g structure. If adding Inkscape layer metadata, retain the namespace and ensure FireCraft's importer ignores/preserves the extension safely. Stable IDs must be deterministic and collision-free.

## 4. Tracer modes and gap behavior

Current code:
- Potrace generates a binary mask per palette color and traces each independently.
- Potrace seam_overlap grows each color mask into neighboring foreground pixels within the union silhouette. It currently defaults to 0; some auto profiles select 1.
- connect_lines performs per-layer morphological closing; this can bridge genuine gaps as well as broken strokes.
- line_thickness grows/shrinks the entire mask.
- VTracer is currently hard-coded to Cutout mode.

VTracer 1.0 documents two modes:
- **Stacked:** complete color regions lie over each other; generally easier to select, recolor and rearrange in design software.
- **Cutout:** shared-boundary mosaic; useful for plotters/cutters, screen printing and coverage-oriented output. It may also be smaller for some detailed/shaded images.

Recommended profile mapping to validate:
| Profile | Candidate tracer mode | Reason |
|---|---|---|
| Editable flat illustration/logo | VTracer Stacked or Potrace with ordered per-color groups | Whole objects are easier to edit |
| Cut/Plotter | VTracer Cutout | One shared edge between adjacent regions |
| Thin line art | Potrace with conservative morphology | Avoid thickening/merging strokes |
| Shaded/rich illustration | Compare VTracer Stacked and Cutout on corpus | Visual fidelity and output size differ by artwork |

Do not select modes from visual intuition alone. Compare the same inputs and record rendered difference, nodes, path bytes, holes, seam/overlap metrics and edit operations.

## 5. Gap diagnosis matrix

Before changing defaults, classify the failure:

| Observed defect | Likely stage | Diagnostic | Candidate fix |
|---|---|---|---|
| White hairline between adjacent colors | Independent Potrace contours or coordinate rounding | Compare raw path boundaries before/after postprocess | Fix rounding; test 1 px seam overlap; later shared-boundary representation |
| Gap appears only when smoothing/simplification enabled | SVG post-processing | Compare path data and rendered diff for each slider independently | Remove unintended integer rounding; curve-aware bounded fitting |
| Gap in VTracer Cutout output | Tracer mode/renderer/importer | Compare VTracer SVG in browser, then FireCraft; verify shared path edges | Check output geometry/import support before modifying tracing |
| Stroke breaks or tiny missing detail | Preprocess, quantization or speck filter | Compare source alpha, prepared label map and raw trace | Adjust threshold, palette and small-component policy |
| Region shape disappears after color reduction | Palette assignment | Compare label map and per-color mask | Correct quantization/profile; preserve rare important colors |
| Seam appears only in preview at small zoom | Raster antialiasing/display sampling | Compare original SVG at 100–400% and export raster | Do not distort vector geometry to fix display-only antialiasing |
| Edge halo around transparency | Alpha premultiplication/background removal | Compare raw decoded RGBA and prepared pixels | Correct alpha handling; do not globally blur |

Every gap fix must include a minimal fixture and a realistic image fixture. Do not increase connect_lines, line_thickness or seam_overlap globally to mask an unrelated defect.

## 6. Curve and topology requirements

Vector Polish should operate as a deterministic post-trace stage over immutable source geometry.

Minimum geometry pipeline:
1. Parse and normalize supported SVG path commands.
2. Preserve subpath, fill-rule, stroke, winding, ID and paint-order metadata.
3. Flatten curves adaptively for measurement only.
4. Detect protected anchors: endpoints, corners, cusps, inflections, narrow necks, intersections and region junctions.
5. Fit piecewise cubic Béziers between protected anchors using a least-squares/adaptive algorithm such as Schneider's method.
6. Measure symmetric source-to-fit and fit-to-source error.
7. Check self-intersections, components, holes, containment, neck width and region boundary agreement.
8. Accept only candidates that pass both geometric and topology gates; otherwise retain the original path.
9. Emit SVG without accidental precision reduction.
10. Recompute from raw trace whenever options change.

Speck cleanup must classify:
- closed filled components;
- open fill subpaths (SVG fill semantics implicitly close them);
- stroke-only/open geometry;
- holes and nested contours;
- tiny isolated details that are meaningful in context.

Do not discard an open stroke as a “zero-area speck”; conversely, do not treat an SVG open fill contour as if it has no fill area. Inspect the actual fill/stroke properties and SVG rendering semantics.

## 7. Performance section and presets

The UI already has Fast/Balanced/Detailed presets and a settings estimate. A new Performance section should add measured information and clear controls, not duplicate preset controls.

Recommended structure:
- Preset choice: Fast / Balanced / Quality (or retain Detailed if that is already part of the UX language).
- Current working dimensions and color-layer count.
- Optional per-stage timings: decode, resize/preprocess, palette, trace, polish, edit/export.
- Output complexity: paths, subpaths, line/cubic segment counts and SVG bytes.
- A clear note when higher resolution or color count is expected to increase processing time/memory.

Keep current behavior as the baseline until corpus data supports changes:
- settings default resolution is 700;
- current maximum resolution is 1,500;
- automatic profiles currently start around 500–700;
- palette default is 8;
- tiny-detail filter defaults to 10.

A proposed Quality preset can use a higher resolution and richer palette, but do not set it to 1,500 for every image. Prefer image-profile-based suggestions with a manual override. Profile-based settings should consider artwork class, dimensions, edge density, transparency and color complexity.

## 8. Definition of done

A profile is complete only when:
- output renders correctly against the reference corpus;
- geometry metrics remain within declared tolerances;
- holes, connected components, region adjacency and paint order are preserved;
- layers and objects are easy to select/recolor/edit in FireCraft;
- SVG IDs and grouping are deterministic;
- output sizes and timings are recorded;
- unsupported or unsafe transformations are skipped and reported;
- raw SVG remains recoverable.
