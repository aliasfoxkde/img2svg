# Layered Color Reconstruction — research notes and source map

This document records verified implementation context and questions the implementing agent must resolve. It does not claim the proposed algorithm is already validated.

## 1. Current source map

| Area | Current location | Verified finding |
|---|---|---|
| Tracer enum/settings | crates/core/src/settings.rs | Potrace and Vtracer only; fields are shared/serialized |
| Auto profile | crates/core/src/auto.rs | Selects existing tracers and can return on a whole-image gradient |
| Palette/assignments | crates/core/src/preprocess.rs | prepare() and prepare_layers() create assignments and can attach a document gradient |
| Whole-image gradient fitter | crates/core/src/gradient.rs | detect_with_options() evaluates one image-wide sample field |
| Per-path gradient prototype | crates/core/src/gradient.rs | apply_region_gradients() samples path bounding boxes; not geometry masked |
| VTracer | crates/core/src/trace.rs | ColorCluster + Hierarchical::Cutout; mode is fixed |
| Potrace path | crates/web/src/main.rs | trace_with_potrace() traces one mask per palette color |
| Worker dispatch | crates/web/src/main.rs | trace_image() explicitly branches for Potrace; every other value routes to VTracer |
| Tracer control | crates/web/src/main.rs | Current dropdown contains Potrace and VTracer |
| SVG/layer contract | docs/planning/vector-polish/OUTPUT-QUALITY.md | Grouping cannot change painter's order |
| Shared interfaces | crates/server, crates/cli, crates/mcp | Already call shared core/settings |

## 2. Existing gradient behavior and limitation

The document-level detector remains useful for an image that genuinely represents one continuous gradient. It is not sufficient for a composed illustration that contains multiple independent gradient-filled shapes and flat-color objects.

The browser Potrace path may return a whole-document gradient before ordinary tracing. The post-trace region-gradient prototype is separately guarded so it does not run if the SVG already contains a linear/radial gradient. These paths are therefore mutually exclusive rather than composable.

The existing prototype:
- Walks SVG path tags.
- Gets a path bounding box.
- Samples source pixels from that rectangle.
- Scores a limited set of linear directions.
- Emits a three-stop linear gradient after fixed score/spread checks.

It does not verify that each sample is inside the actual path, does not robustly split disconnected components in a compound path, and does not fit local radial/mesh gradients. It may mix neighboring objects into its fit. Treat it as a prototype and a reuse candidate, not as the finished solution.

## 3. Core algorithm question

The key challenge is to identify a gradient-filled object as one region before quantization has converted the gradient ramp into many palette labels.

Promising deterministic pipeline:
1. Build an edge-preserving region proposal map from source pixels.
2. Extract connected components and source masks.
3. Fit candidate gradient models inside each mask.
4. Claim accepted gradient regions before solid-color palette assignment.
5. Quantize and trace remaining pixels as flat-color regions.
6. Assemble both types of objects in painter's order.

Evaluate existing VTracer/visioncortex segmentation in Stacked mode against edge-aware region-adjacency merging or seeded region growing. Prefer the simplest method that passes the fixture corpus.

Do not rely only on exact-color connected components: smooth gradients contain many different colors. Do not rely only on bounding rectangles: unrelated pixels may lie inside those bounds.

## 4. Verify VTracer Stacked against the pinned dependency

The repo uses VTracer 1.0 and currently hard-codes Cutout hierarchy in crates/core/src/trace.rs. Project documentation records Stacked as a candidate for complete region stacking/editability and Cutout as a coverage/shared-boundary option.

Before choosing Stacked:
- Verify the exact enum/API in the pinned vtracer 1.0 dependency and Cargo.lock.
- Compare actual SVG/IR results for flat, shaded, multi-gradient and plotter fixtures.
- Verify region coverage, painter's order and connected-component separation.
- Do not assume a newer upstream README describes the pinned crate exactly.

Layered Color may use Stacked as a backend/stage, but it must still solve pre-quantization gradient-region recognition and logical SVG layer structure.

## 5. Region-gradient fitting requirements

Each candidate gradient region needs an independent fit and SVG paint definition. Return model type, region coordinates, stops or mesh grid, confidence/residual diagnostics and deterministic identity.

Sample only inside the actual candidate geometry. Exclude transparent and contaminated boundary pixels when appropriate. Let the vector path bound the fill. Multiple defs IDs and url references must remain valid after editing, SVG rebuild, minification and export.

## 6. Useful upstream/project references

- VTracer upstream project: https://github.com/visioncortex/vtracer
- VTracer algorithm documentation: https://www.visioncortex.org/vtracer-docs/
- Project output-quality contract: https://github.com/aliasfoxkde/img2svg/blob/main/docs/planning/vector-polish/OUTPUT-QUALITY.md
- Project gradient code: https://github.com/aliasfoxkde/img2svg/blob/main/crates/core/src/gradient.rs
- Project VTracer code: https://github.com/aliasfoxkde/img2svg/blob/main/crates/core/src/trace.rs

The repository source and pinned dependency are authoritative. Treat upstream links as research leads, not permission to copy code or alter dependencies without review.
