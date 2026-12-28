# Agent handoff — Layered Color Reconstruction

Work only on branch **feat/layered-color-reconstruction**. Do not merge, tag, release or deploy.

Read:
1. [ARCHITECTURE.md](ARCHITECTURE.md) — pipeline, verified source findings, multi-gradient and SVG-layer contracts.
2. [ROADMAP.md](ROADMAP.md) — ordered phases and completion gates.
3. [VALIDATION.md](VALIDATION.md) — fixtures, benchmarks and acceptance tests.
4. [Existing output-quality contract](../vector-polish/OUTPUT-QUALITY.md).
5. [Current architecture](../../architecture.md), [API contract](../../api.md) and [implementation tracker](../../IMPLEMENTATION-TRACKER.md).

Implement phase by phase. Add **Layered Color · experimental** as a third Tracer option with a distinct Rust core dispatch. Keep Potrace/VTracer behavior and defaults unchanged.

Critical requirement: identify regions and fit gradients before palette quantization fragments a smooth gradient into many shades. Fit using pixels masked to the actual region, collapse each accepted gradient region into one gradient-filled vector object, and support multiple independent gradients plus ordinary flat-color layers in one SVG. Never use one whole-document gradient for this mode or sample only a path's bounding box.

Preserve connected components, holes, transparency, stable IDs, SVG painter's order and FireCraft editability. Reuse existing settings where possible; add only measured, serde-compatible advanced parameters. Keep algorithms deterministic, local, Rust/WASM-compatible and shared by browser/API/CLI/MCP.

Complete every ROADMAP gate and record actual test/benchmark evidence in VALIDATION.md. Compilation alone is not acceptance. Finish with changed files, test results, before/after metrics, limitations and a PR-ready summary; leave the branch unmerged.
