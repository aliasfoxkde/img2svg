# Layered Color Reconstruction — validation plan

Status: acceptance requirements; implementing agent must record actual results.
Branch: feat/layered-color-reconstruction
Baseline: main / v0.6.0 at f5151ba486f4907a0a8a86f75c9c8ada6fb046ba

## 1. Validation principles

A result is successful only when structure/complexity improves while appearance and editability remain correct. Do not accept based only on smaller SVGs or fewer paths.

Measure and inspect:
1. Visual fidelity at multiple scales.
2. Region/component and hole topology.
3. Gradient fit correctness and false-positive rate.
4. SVG structure, stable IDs, logical color membership and painter's order.
5. Path count, subpath count, segment count, node complexity and SVG bytes.
6. Per-stage timing and peak memory.
7. Native/WASM/API/CLI/MCP consistency and FireCraft interoperability.

Keep original pixels and raw trace data available for comparison. Record exact commit, settings, toolchain, browser and corpus version. All benchmarks must be repeatable.

## 2. Required artwork classes

Use existing samples plus deterministic generated fixtures. Record provenance and licenses for additional external artwork.

| Class | Examples | Main risks |
|---|---|---|
| Flat vector-like art | Logos, icons, posters, limited-palette illustration | Excess colors and fragmented shapes |
| Thin line art | Black outlines, fine strokes, small gaps | Lost lines, thickening and broken seams |
| Shaded illustration | Smooth object shading, highlights, shadows | Gradient bands and over-smoothing |
| Multi-gradient | Several independent gradient-filled objects | Global detector treats entire page as one gradient |
| Mixed | Flat shapes, gradient shapes, text and outlines | One pass erases or flattens another region |
| Geometry stress | Concave shapes, holes, nested/interleaved colors | Fill-rule, winding, painter-order changes |
| Transparency | Transparent backgrounds and antialiased alpha | Halos, background leakage and invalid sampling |
| Compressed/noisy | JPEG ringing, antialiasing and subtle noise | False regions, false gradients and palette bloat |
| Negative gradient cases | Textures, low-poly art, flat noisy fills and patterns | False-positive gradient classification |
| Scale stress | Small, 700 px baseline, 1500 px max and large images | Threshold instability and memory spikes |

## 3. Required synthetic gradient fixtures

Generate fixtures deterministically in Rust so expected shapes and gradients are known.

- Horizontal linear gradient clipped to a nonrectangular shape.
- Rotated linear gradient clipped to a concave shape.
- Vertical linear gradient and off-center radial gradient.
- Two separate linear gradients with different directions and colors.
- Two radial gradients with different centers/radii.
- One linear plus one radial gradient in the same SVG.
- Two gradients separated by a solid-color object.
- Gradient region partially overlapping another object with interleaved painter order.
- Gradient object containing a hole/nested contour.
- Gradient touching the image boundary.
- Small gradient surrounded by high-contrast text, outlines and flat colors.
- Antialiased gradient boundary with JPEG compression.
- Gradient over transparent background and partial alpha.
- Flat fill with subtle JPEG noise (must remain flat).
- Low-poly/faceted illustration (must not be misclassified as smooth gradient).
- Multi-hue ramp where first/last stop colors are similar.
- Adjacent gradient regions separated by a hard edge.
- Large whole-image gradient (legacy tracers must retain their existing behavior).

Acceptance for multi-gradient fixtures: at least two independent gradient objects/definitions are present, each has valid references, and unrelated flat regions remain solid. The gradient shades must not become additional color layers.

## 4. Core algorithm tests

### Region proposal and segmentation
- Region IDs/order and SVG output are deterministic across repeat runs.
- Connected and disconnected same-color objects are handled distinctly as components but can share logical color-layer membership.
- Strong outlines separate regions; smooth within-shape color ramps do not split into many shade bands.
- Antialiasing does not produce uncontrolled one-pixel region counts.
- Alpha-zero pixels are excluded; partial alpha is preserved consistently.
- Region count, samples and temporary allocations are bounded.
- Thin necks, important small components and holes survive.
- Low segmentation confidence triggers a clear deterministic fallback.

### Gradient fitting
- Samples are constrained to the actual region geometry, not only its rectangular bounds.
- Pixels from adjacent shapes/background do not contaminate the fit.
- Fit diagnostics include model kind, parameters, stops, confidence and residual.
- Auto chooses model per region; forced Linear/Radial/Mesh/Averaged modes apply per region.
- Off disables gradient fitting without disabling Layered Color.
- Low confidence, texture, noise or insufficient color spread remains a flat fill.
- Multiple gradients get unique deterministic IDs and distinct geometry/coordinates.
- Gradient stop count does not affect solid Color Layers count.
- Coordinates remain correct after SVG normalization/transforms.
- All url references resolve; unused/duplicate definitions are cleaned safely.

### Geometry and SVG
- Interleaved painter order renders identically to the reference.
- Grouping never moves objects in painter order.
- Holes, fill-rule, winding, transparency and stroke semantics are preserved.
- Gradient fill is clipped by its vector geometry; no document-wide gradient rectangles.
- IDs are stable on repeated traces with identical source/settings.
- Report paths and segments separately.
- No automatic same-fill compound-path merge unless proven safe.
- Recolor/hide/delete/merge/reorder preserve gradient references.
- SVG cleanup/minification and exports preserve defs, IDs, gradients and required metadata.

## 5. Comparative benchmark

Extend the existing quality benchmark and sample manifest. Do not create a competing benchmark or overwrite historical baselines.

For each sample compare:
- Potrace baseline.
- VTracer Cutout baseline.
- VTracer Stacked candidate, if supported by the pinned crate.
- Layered Color with region gradients on.
- Layered Color with region gradients off.

Record:
- Source bytes/dimensions and effective trace dimensions.
- Solid palette count, logical color layers and gradient regions/definitions.
- Components, paths, subpaths, line segments and cubic segments.
- SVG and SVGZ bytes.
- Decode, preprocessing, region segmentation, gradient fitting, quantization, tracing, assembly and post-process timings.
- Peak memory or best available native/WASM memory proxy.
- PSNR, SSIM and localized high-error tile fraction using the existing benchmark method.
- Hole/component and region-boundary differences.
- Visual review notes for outlines, gradient boundaries and painter order.

Report results by artwork class, not median alone. Existing historical 26-sample comparisons found Histogram led median PSNR and localized error; retain Histogram as default unless a separately measured result justifies a change.

## 6. Acceptance thresholds and decision rules

Set numerical tolerances only after Phase 0 has rerun the existing benchmark on the implementation checkout. Do not invent PSNR/SSIM thresholds without verifying the harness and baseline.

Minimum release-candidate criteria:
- No critical topology, transparency, painter-order or missing-object regression in required fixtures.
- Multi-gradient fixtures retain multiple independent gradient-filled objects and do not output one gradient per shade band.
- Flat/noisy/low-poly negative fixtures do not receive unacceptable false gradient fills.
- Layered Color reduces redundant regions/path or segment complexity on target flat/mixed artwork without material visual-quality loss.
- No unexplained regression on the existing sample corpus; expected class-specific tradeoffs are documented.
- Identical source/settings produce deterministic SVG and stable IDs.
- Native and WASM outputs agree within documented tolerance.
- Runtime and memory remain bounded at 1500 px manual resolution and agreed large-file limits.
- Potrace/VTracer behavior remains stable on the existing corpus unless a separately approved fix is included.

## 7. Browser and integration tests

- Tracer selector presents all three modes and persists Layered Color across reload.
- Mode changes launch a new trace; stale worker results cannot overwrite current output.
- Contextual controls appear only when applicable and explain per-region gradient semantics.
- Gradient Auto/Off/Linear/Radial/Mesh/Averaged behavior matches the selected tracer mode.
- Presets, reset, sample load and import restore expected defaults.
- Worker and no-worker paths use the same core implementation.
- Test CSR UI on desktop, tablet and narrow mobile widths.
- API, CLI and MCP deserialize layered_color and call the shared core route.
- Old Settings JSON without new fields remains valid.
- FireCraft receives exact SVG bytes, imports and renders the same appearance, and can edit representative flat and gradient objects.
- Confirm conversion remains local; no input artwork is uploaded.

## 8. Commands and evidence

At minimum rerun the repository's current commands (adjust only when the workspace itself changes):

~~~sh
cargo fmt --all -- --check
cargo test --locked -p img2svg-core
cargo test --locked -p img2svg-server -p img2svg-cli -p img2svg-mcp
cargo clippy --workspace --all-targets -- -D warnings
cargo build --locked -p img2svg-web --target wasm32-unknown-unknown --release
npm test
npm run test:e2e
~~~

Run the existing quality benchmark as documented in docs/IMPLEMENTATION-TRACKER.md with the pinned sample corpus and identical settings for all tracers. Save new CSVs using the established benchmark convention; preserve old baseline files.

For every command, record pass/fail, exact commit, target/toolchain/browser and environmental blockers. A command not started or timed out is not a pass.

## 9. Final acceptance report

The agent must provide:
- Summary and list of changed files.
- Actual tracer/settings/UI behavior.
- Region segmentation and gradient fitting approach, with rationale.
- Before/after renders and benchmark CSV paths.
- Exact test commands/results.
- Native/WASM/API/CLI/MCP parity evidence.
- FireCraft import/render/edit results or an explicit blocker.
- Known limitations and false-positive/false-negative examples.
- Recommendation: keep experimental, revise or promote later.

No merge, release or deployment is authorized by this plan.
