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

The `A/a` elliptical arc command is not a straight line. It encodes radii, x-axis rotation, large-arc flag, sweep flag and an endpoint. The earlier internal parser defect that replaced arcs with a line to the endpoint has been fixed in the current branch: svg.rs now applies endpoint-to-center conversion and emits cubic segments. Retain that implementation and expand differential fixtures for the full W3C edge-case matrix before claiming full arc fidelity.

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



## 10. QR Code standards and practical capacity

QR Code Model 2 is standardized as ISO/IEC 18004. DENSO WAVE documents 40 symbol versions, from 21 × 21 through 177 × 177 modules. Capacity depends on the QR version, encoding mode and error-correction level; therefore a URL is not safely bounded by one universal character count.

Primary references:
- QR Code outline and standard capacity: https://www.qrcode.com/en/about/standards.html
- Version and capacity tables: https://www.qrcode.com/en/about/version.html
- Error correction levels: https://www.qrcode.com/en/about/error_correction.html
- Quiet-zone / four-module margin: https://www.qrcode.com/en/howto/code.html

DENSO lists a maximum of 2,953 bytes in byte mode at level L for the largest Model 2 symbol; higher error correction reduces capacity. DENSO describes level M as approximately 15% codeword restoration and notes it is the most commonly selected level. The QR renderer must still account for the complete UTF-8 URL, including the FireCraft origin, hash/import keys, filename and base64url payload. The direct SVG link policy of 500,000 bytes is not a QR capacity guarantee.

**Decision:** use level M for normal screen/print sharing and rely on the encoder's real fit result. Do not silently downgrade to L or split the payload into multiple symbols. Use a four-module quiet zone, dark modules on a uniform light background, and no center logo in the initial implementation. A QR that technically encodes but cannot be scanned consistently is not a successful feature.

## 11. QR encoder options

### Nayuki qrcodegen (preferred initial candidate)

- Project: https://www.nayuki.io/page/qr-code-generator-library
- Rust crate: https://docs.rs/qrcodegen/latest/qrcodegen/
- Source: https://github.com/nayuki/QR-Code-generator
- License: MIT, as documented by the upstream project.

The project documents all 40 Model 2 versions and four error-correction levels, text/byte encoding, automatic smallest-fitting version selection, and raw module access. The Rust implementation is documented as pure Rust with no third-party crate dependencies. This makes it a strong fit for the existing Rust/WASM app and custom self-contained SVG/PNG rendering.

Limitations/verification:
- Pin a version only after inspecting its current crate API and license metadata.
- Build the actual `wasm32-unknown-unknown` target; do not infer browser compatibility from a native test alone.
- Confirm the library's too-long input error maps to a user-facing capacity failure.
- Keep rendering code in img2svg and maintain an explicit quiet-zone border.

### Alternatives to compare, not accumulate

- `qrcode` Rust crate: https://docs.rs/qrcode/latest/qrcode/ — encoder with rendering modules; inspect target features and optional image dependencies before adopting.
- `qrcode-generator` Rust crate: https://docs.rs/qrcode-generator/latest/qrcode_generator/ — documents Model 2, Micro QR and rMQR, matrix export, PNG/SVG rendering; may be broader than this feature requires.

Select one library. Prefer a small, auditable pure-Rust dependency that builds to WASM and exposes the module matrix. Avoid introducing a JS QR package if a Rust encoder already fits the app architecture, unless actual build/UX testing demonstrates a reason.

## 12. Native device sharing and fallback semantics

MDN references:
- Web Share API: https://developer.mozilla.org/en-US/docs/Web/API/Web_Share_API
- `Navigator.share()`: https://developer.mozilla.org/en-US/docs/Web/API/Navigator/share

The Web Share API opens the OS/browser sharing mechanism for supported data. It is not Baseline across all widely used browsers, requires a secure context in supporting environments, and requires transient user activation. Share targets are chosen by the browser/OS, not by the app.

**Decision:** expose `Share via Device` as a progressive enhancement. Invoke `navigator.share()` synchronously from the user's click path with the canonical FireCraft link. Unsupported API → copy the same URL and announce the fallback. Successful resolution → report share handoff success. `AbortError` → report cancellation, not success and not a failure. Other rejections → report the failure clearly; do not silently swallow them or share a different URL. Validate iOS Safari and Android Chrome where available, plus desktop unsupported paths.

## 13. Existing share-path defects to resolve

The current source snapshot reveals:
- The generic Share handler can share the img2svg landing page when the payload exceeds the direct-link cutoff. That is not a share of the current artwork.
- The Web Share promise only updates success when fulfilled; rejection/cancellation is not surfaced.
- The link builder is duplicated across Share and Copy FireCraft Link.
- The current share compaction calls path smoothing and non-zero simplification after minification. That can alter geometry even though the operation is presented as sharing the output.

**Decision:** implement one tested lossless direct-link builder. If the exact final SVG cannot fit, return an explicit typed error. Do not silently replace content or geometry. Native Share and QR must both consume the exact same URL as Copy FireCraft Link.

## 14. Data URI copy formats and safety

The proposed CSS/HTML copy actions embed the final SVG in a base64 `data:image/svg+xml` URI. This avoids quote-escaping raw XML in attributes and makes the snippet self-contained. It also expands payload size and can create very large clipboard values; benchmark/test realistically sized outputs and surface clipboard errors.

- Derive CSS class names from a fixed safe identifier, not user filenames.
- Derive alt text from a sanitized basename and HTML-escape it.
- Validate aspect ratio from a positive, finite viewBox width/height pair or a safe positive width/height fallback; omit dimensions rather than emit `NaN`, `Infinity` or malformed CSS.
- Do not add remote resources or hidden network fetches.
- The current application traces raster inputs; nevertheless, treat filenames as untrusted and keep serialization/escaping tests.

## 15. Further geometry implementation cautions

The first roadmap is ambitious. Keep the curve fitter and topology engine independently testable and avoid implementing every candidate algorithm at once.

- Make parser normalization a documented subset contract. Unknown commands/elements or unsupported fill/rendering semantics must be preserved unchanged or cause the affected path to be skipped.
- Compare Schneider fitting against the existing Potrace and VTracer spline outputs before adding a second smoothing pass.
- Do not assume that Douglas–Peucker, Visvalingam–Whyatt, primitive fitting and cubic fitting can be safely composed in one pass. Benchmark candidates separately against the same corpus.
- Shared-boundary reconstruction is substantially harder than per-path simplification. Start by detecting/diagnosing coincident boundaries; only enable canonical shared-edge replacement after seam/topology tests can prove correctness.
- Ship conservative opt-in profiles first. Promote defaults only with before/after fixtures and documented per-class evidence.



## 16. VTracer 1.0: Stacked versus Cutout for output intent

Official VTracer documentation, “Stacked vs cutout mode” (published 2026-11-22):
https://vtracer.app/kb/stacked-vs-cutout

VTracer describes two different region representations:
- **Stacked:** whole color shapes overlap in document order. The documentation recommends this for logos, icons and illustrations that users will edit, recolor or rearrange.
- **Cutout:** a seam-free coverage mosaic with shared boundaries. The documentation recommends it for cutting, plotting, screen printing, embroidery and other workflows where every location should belong to exactly one region. Depending on the image, Cutout may also produce smaller SVG output.

Current img2svg code hard-codes VTracer Cutout mode. Therefore the current default is not necessarily the best output structure for editable artwork.

**Recommendation:** expose output intent separately from tracer choice, then configure VTracer Stacked or Cutout accordingly. Validate both on identical fixtures and compare editability, paint-order rendering, path count, bytes, shared-edge consistency and export behavior. Do not select a new default before corpus results.

## 17. SVG paint order and fill semantics

W3C SVG 2 rendering model:
https://www.w3.org/TR/SVG/render.html

W3C SVG 2 painting and fill-rule:
https://www.w3.org/TR/SVG/latest/painting.html

Relevant semantics:
- SVG paints successive objects using the painters model; later document-order elements paint on top of earlier elements.
- Fill behavior treats an open subpath as if a closing segment joins its last point to its first point.
- The fill-rule property determines interior regions using either nonzero or evenodd winding.

**Recommendation:** do not regroup same-color paths by sorting them into color buckets. Preserve document order and only physically group runs where moving them cannot change overlaps. Treat open filled contours and stroke-only paths differently in speck removal.

## 18. SVG optimizer behavior: selective structural cleanup

SVGO references:
- Default preset: https://svgo.dev/docs/preset-default/
- Path data conversion: https://svgo.dev/docs/plugins/convertPathData/
- Numeric cleanup: https://svgo.dev/docs/plugins/cleanupNumericValues/
- Path merging: https://svgo.dev/docs/plugins/mergePaths/

SVGO's default preset includes transformations such as collapseGroups and mergePaths as well as numeric/path conversion. The individual plugins can reduce path syntax and numeric text, but collapsing groups or merging paths may reduce editability and may change document organization.

**Recommendation:** do not apply a generic default preset blindly to Editable SVG. For Optimized SVG, build an explicit, tested plugin/transform allowlist. Keep precision as a documented tolerance. Keep group collapsing, ID cleanup and path merging opt-in and gated by paint-order, fill-rule, opacity, stroke, clipping and topology equivalence.

The current img2svg post_process_paths implementation uses whole-unit coordinate rounding when simplification or smoothing is active. This is not an acceptable general optimization policy and should be corrected before increasing the optimizer's scope.

## 19. Large-file Web Share and IndexedDB transfer options

MDN Web Share API:
https://developer.mozilla.org/en-US/docs/Web/API/Web_Share_API

MDN Navigator.canShare:
https://developer.mozilla.org/en-US/docs/Web/API/Navigator/canShare

Web.dev file-sharing example:
https://web.dev/articles/web-share

The Web Share API can share URLs and files on supported secure-context browsers. File support should be tested with navigator.canShare({files}); target availability is OS/browser-specific. navigator.share must be invoked from a transient user activation such as the user clicking the Share button.

**Recommendation:** add an SVG File option for outputs too large for the current direct FireCraft URL. This shares a file to OS-selected targets; do not claim that FireCraft is a guaranteed recipient. On unsupported systems, offer Download SVG.

MDN IndexedDB same-origin model:
https://developer.mozilla.org/en-US/docs/Web/API/IndexedDB_API/Basic_Terminology

IndexedDB databases are scoped to an origin (scheme, host and port), not the path. img2svg and FireCraft Pages pages on the same HTTPS origin can therefore potentially access the same database, subject to browser storage policy.

**Recommendation:** a one-time IndexedDB handoff is a plausible larger same-browser transfer path, but requires a coordinated receiver implementation in FireCraft. Use a random nonce, bounded size, a short TTL, single-use consumption and cleanup. This is not cross-device transfer. Cross-device sharing requires a retrievable URL and therefore a hosting/storage policy.

## 20. Image dimension and decoded-memory limits

Rust image crate decoder limits:
https://docs.rs/image/latest/image/struct.Limits.html

The image crate exposes strict maximum width/height limits and a best-effort max_alloc limit. Decoder support varies; callers must not assume every decoder enforces all limits.

Browser createImageBitmap:
https://developer.mozilla.org/en-US/docs/Web/API/Window/createImageBitmap

createImageBitmap accepts resizeWidth, resizeHeight and resizeQuality options. It is widely available, but the exact decode/resampling path and color/EXIF behavior must be tested for the app's supported formats.

**Recommendation:** compressed upload size is not a sufficient resource policy. Probe image dimensions where possible, apply checked width × height × 4 arithmetic, enforce a decoded-pixel/memory budget, and test browser and Rust/JXL paths. Evaluate createImageBitmap resizing as a path to a bounded output bitmap, but do not assume that every browser avoids all full-resolution decode memory internally.

## 21. Morphological operation performance

Marcel van Herk, “A fast algorithm for local minimum and maximum filters on rectangular and octagonal kernels,” Pattern Recognition Letters (1992):
https://www.sciencedirect.com/science/article/pii/016786559290069C

The paper describes local max/min filters using a fixed number of comparisons per pixel independent of kernel size, based on separability and forward/backward block recurrences.

**Recommendation:** this is a candidate for optimizing rectangular dilation/erosion, including the current square-neighborhood grow/erode helpers. The current radius is small (up to a few pixels), so do not implement a more complex morphology engine unless measured image profiles show it is a material bottleneck. Compare byte-for-byte output to the existing implementation for all supported radii and edge conditions.

## 22. WebAssembly SIMD deployment constraints

Rust wasm32 SIMD documentation:
https://doc.rust-lang.org/core/arch/wasm32/index.html

Rust documents simd128 as a compile-time WebAssembly feature. Unlike common native CPU dispatch patterns, there is not an equivalent normal runtime CPU feature detection mechanism for one wasm module to safely choose the SIMD path after startup; the shipped module must be compatible with the engines that load it.

**Recommendation:** optimize scalar algorithms and memory behavior first. If SIMD is justified, decide how to ship a SIMD-enabled module and a scalar-compatible fallback/selection path. Do not globally compile the only production WASM bundle with simd128 without an explicit supported-browser policy and tests.
