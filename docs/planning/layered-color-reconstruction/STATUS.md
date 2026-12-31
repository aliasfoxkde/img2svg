# Layered Color · experimental

## Shipped into the app source

`tracer: "layered_color"` is available in the browser's Tracer selector and in the shared `Settings` JSON used by the native API, CLI, and MCP tool. The default remains Potrace. The browser compiles the same Rust core to WASM; selecting Layered Color routes tracing through the shared region-first implementation.

The tracer segments connected regions in OKLab before quantizing non-gradient pixels. It fits qualifying regions independently and emits SVG `<linearGradient>` or `<radialGradient>` definitions referenced by editable paths. A source may contain more than one gradient and ordinary solid-color objects at once. Current per-shape fitting does not create mesh gradients; Mesh mode leaves those regions solid.

## Validation evidence

- `cargo test -p img2svg-core`: passed, including 209 unit tests, three layered color fixture tests, and the output-quality contract. The fixture checks two independent gradient definitions plus one solid path; the JPEG fixtures check deterministic linear and radial output.
- `cargo test -p img2svg-cli`: passed, including a settings-file conversion that emits a gradient-filled path.
- `cargo test -p img2svg-server`: passed, including HTTP multipart settings selecting Layered Color and returning an SVG gradient.
- `cargo test -p img2svg-mcp`: passed, including an MCP conversion request selecting Layered Color and returning an SVG gradient.
- `trunk build --release --public-url ./` in `crates/web`: passed.
- Focused Playwright run (`Layered Color traces`, General settings, mobile panel behavior): 3 passed. The browser test downloaded the WASM-traced SVG and confirmed the gradient definition and path reference.

## Remaining quality gates

- Gradient detection precision/recall and shape-boundary fidelity need a labeled fixture set spanning overlapping shapes, textured fills, antialiasing, and low-contrast ramps.
- There is no stage timing or peak-memory benchmark for the region-first tracer yet. Segmentation retains per-pixel labels, OKLab values, and region pixel lists, so large images can use substantially more memory than Potrace/VTracer.
- Native/WASM correctness has coverage on representative gradient fixtures, but the browser check does not compare byte-identical SVG with native output. Cross-target tolerance and broader parity coverage remain open.
- FireCraft rendering and import compatibility have not been independently verified for multiple gradient references.
- Per-shape mesh fitting is unsupported; Mesh mode currently keeps regions as solid fills.

Keep the tracer labeled experimental until these gates have evidence. Existing Potrace and VTracer defaults and paths remain covered by the current core and output-quality tests.
