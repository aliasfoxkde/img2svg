# Vector Polish and sharing workflow — implementation roadmap

## Scope and sequencing

This roadmap has three coupled outcomes:
1. Correctness and testability of SVG path geometry.
2. A deterministic Vector Polish stage that produces cleaner vector structure.
3. The compact export/share UI described in [UI-SHARE-MENU.md](UI-SHARE-MENU.md).

Keep the base trace unchanged. Polish should be repeatable, reversible and independently measurable.

VP-000 baseline/source verification is the common prerequisite. The sharing/UI workstream may proceed in parallel with parser/geometry work once the final-output state contract and canonical FireCraft URL contract are agreed. The geometry workstream must still pass its own parser, measurement and topology gates before Vector Polish is enabled.

---

## Phase 0 — Baseline, fixtures and observability (P0)

### VP-000 — Verify branch and current source
- Confirm this branch descends from the intended `main` commit.
- Re-read `crates/core/src/svg.rs`, `preprocess.rs`, `trace.rs`, `settings.rs`, `crates/web/src/main.rs`, `crates/web/styles.css` and existing tests.
- Record exact current test counts, CI status and build commands. Do not copy stale counts from old planning docs.
- Identify existing code from parallel branches or recent commits and preserve it.

**Done when:** a baseline report is added to `docs/planning/vector-polish/VALIDATION.md` or a linked report; no assumptions depend on stale line numbers.

### VP-001 — Build a permanent vector quality corpus
- Curate samples from the existing sample catalog plus original CC0/user-authorized fixtures.
- Include: simple logo, multicolor logo, flat icon, smooth illustration, shaded illustration, line art, scan/noisy sketch, thin strokes, small holes, tight concavities, nested regions, overlapping-looking color layers, text-like shapes and transparent artwork.
- Store fixture metadata: source/license/provenance, class, expected palette/geometry behavior, critical features and known failure modes.
- Add raster input and reviewed reference SVGs where rights permit. Avoid embedding copyrighted reference artwork without permission.
- Add a reproducible command/script to generate baseline and candidate SVGs.

**Done when:** each artwork class has at least two cases and every geometry change can be compared to a known baseline.

### VP-002 — Define SVG quality metrics and diagnostics
- Count path elements, subpaths, line segments, cubic segments, anchors, tiny subpaths and output bytes.
- Record maximum and percentile symmetric contour deviation against the baseline geometry or reference mask.
- Record topology: connected components, holes, ring count, containment, self-intersections and minimum neck clearance where measurable.
- Record execution time and peak memory for core operations.
- Distinguish geometry metrics from perceptual image similarity. A reduction in node count alone is not a quality win.
- Expose metrics to test/report tooling first; avoid adding a complex UI metrics panel unless already present or required.

**Done when:** the same corpus produces a deterministic JSON/CSV report, and metrics can be calculated for both raw and polished SVG.

## Phase 1 — SVG path correctness and robust geometry foundations (P0)

### VP-100 — Audit parser and serializer command coverage
- List supported commands and ensure repeated argument groups, absolute/relative coordinates, exponent notation, signs, shorthand commands, closepath and multiple subpaths are handled.
- Add round-trip tests for commands emitted by both Potrace and VTracer.
- Ensure parser errors are explicit; unsupported commands never silently degrade.

**Done when:** parser/serializer tests cover all supported syntax and malformed paths remain unchanged or fail safely.

### VP-101 — Fix elliptical arc handling
- Current `A/a` parsing emits a line to the arc endpoint. This is geometrically incorrect.
- Implement SVG endpoint-to-center conversion per W3C SVG implementation notes and a bounded-error cubic approximation, or preserve arcs as a first-class segment and restrict operations accordingly.
- Cover equal endpoints, zero radii, radii correction, rotation, large-arc/sweep flags, relative arcs and degenerate arcs.
- Verify transforms and serialization preserve rendered geometry.

**Done when:** arc tests compare sampled original arc geometry to converted output within a defined tolerance; no arc is silently replaced by a chord.

### VP-102 — Normalize subpath and fill semantics
- Preserve closed/open status, direction/winding, fill-rule and path boundaries.
- Confirm how Potrace and VTracer encode holes and nested regions.
- Add fixtures for nonzero and evenodd behavior; if parser model cannot preserve fill rules/holes, do not optimize those paths until it can.
- Preserve path attributes not owned by the optimizer.

**Done when:** round-trip rendering preserves holes and filled areas under the supported path/fill contract.

### VP-103 — Adaptive flattening and geometric measurement
- Add bounded-error curve flattening for measurement, intersection and validation only.
- Use de Casteljau subdivision or another numerically robust adaptive approach.
- Use a local coordinate scale derived from viewBox and document dimensions.
- Add point-to-segment, point-to-cubic and symmetric sampled-boundary distance helpers.
- Document numeric epsilon and degenerate handling.

**Done when:** flatness/error tests pass across tiny/large coordinates, loops, cusps, high curvature and nearly straight curves.

## Phase 2 — Deterministic Vector Polish engine (P0/P1)

### VP-200 — Introduce isolated Vector Polish API
- Add `crates/core/src/vector_polish/` (or a smaller module if justified).
- Define input/output structures, options, diagnostics and metrics.
- API must accept SVG produced by either tracer and return SVG plus a report/result; malformed/unsupported fragments must fall back without corrupting the source.
- Make the operation deterministic and independent of browser/DOM.
- Keep original SVG separately in the web state; polished output is derived from it, never used as the new baseline.

**Done when:** unit tests call polish without WebAssembly or Leptos.

### VP-201 — Corner, cusp and smooth-run classification
- Detect candidate corners using turning angle, tangent change, local curvature and neighborhood scale.
- Protect endpoints, sharp cusps, intentional corners, inflections and topology-critical vertices.
- Avoid interpreting raster stair-step noise as thousands of intentional corners.
- Add cases for stars, rectangles, rounded shapes, sharp logo tips, handwriting and organic curves.

**Done when:** protected corners remain within tolerance while smooth runs can be merged/fitted.

### VP-202 — Adaptive piecewise cubic Bézier fitting
- Implement or adapt Schneider's curve-fitting method: chord-length parameterization, least-squares handle estimation, reparameterization, max-error detection and recursive split.
- Fit only between classified anchors; preserve fixed corners.
- Enforce G1 tangent continuity only where the original path is classified smooth.
- Keep C1 continuity optional and avoid forcing it where it distorts the contour.
- Reject fits that exceed forward/reverse error tolerance or violate topology.
- Include line fitting where deviations are negligible.
- Do not simply round every corner or run Chaikin indiscriminately over all anchors.

**Done when:** representative paths reduce redundant geometry while bounded contour error and protected corners pass.

### VP-203 — Simplify existing Bézier chains
- Merge adjacent cubics only when the combined fit remains within tolerance.
- Remove near-zero or redundant segments safely.
- Detect collinear/near-collinear control handles and collapse to lines when justified.
- Preserve inflections, cusps, loop structure, self-avoidance and segment direction.
- Keep a conservative no-op fallback.

**Done when:** cubic-heavy Potrace and VTracer outputs are materially simplified; tests demonstrate the previous polyline-only gap is fixed.

### VP-204 — Topology-aware cleanup and speck policy
- Replace endpoint-only area estimation for cubic subpaths with an accurate flattened contour estimate (or analytic Bézier area where suitable).
- Separate open strokes from closed filled components; do not discard open paths as zero-area specks.
- Evaluate component area, perimeter, width, contrast/region context and relation to nearby shapes rather than area alone.
- Preserve holes and nested contours; prevent self-intersections and collapsed necks.
- Make cleanup thresholds scale-aware and conservative.
- Retain raw trace when validation detects topology damage.

**Done when:** tiny noise is removed without dropping meaningful isolated details, thin lines, holes or narrow connectors.

### VP-205 — Detect region adjacency and shared-boundary candidates (diagnostics only)
- Build a read-only adjacency graph from traced regions/layers and identify coincident or near-coincident boundaries.
- Record candidate shared edges, direction/orientation, overlap extent, confidence and ambiguous cases.
- Do not modify path geometry in this task. Detection must be measurable independently of reconstruction.
- Preserve layer draw order, cutout/stacking semantics and source SVG exactly.
- Add seam-specific fixtures and diagnostics for adjacent color regions, nested regions, overlaps and near-touching shapes.

**Done when:** adjacency detection is repeatable and validated against labelled fixtures, with false positives/negatives documented and zero geometry mutation.

### VP-209 — Canonical shared-boundary fitting (gated follow-up)
- Implement only after VP-205 demonstrates reliable adjacency detection and VP-202/203 curve fitting passes standalone validation.
- Where confidence and topology checks permit, fit one canonical shared boundary and derive both region sides from the same representation.
- Validate both sides of the edge, fill ownership, orientation, winding, holes, cutouts and draw order after every replacement.
- If either side cannot be proven safe, retain both original boundaries and report the skipped pair.
- Do not use independent per-region fitting as a substitute for shared-edge handling.

**Done when:** the shared-boundary corpus retains exact adjacency within the declared seam tolerance, with no new gaps, overlaps, holes or region-order changes.

### VP-206 — Conservative geometric primitive recognition
- Detect line, circle, ellipse, rectangle and rounded-rectangle candidates only when residual error is below the same geometric quality threshold.
- Preserve artwork style; do not force organic shapes into primitives.
- Preserve intentional asymmetry unless an optional symmetry correction explicitly allows a bounded adjustment.
- Primitive replacement must be opt-in or part of a conservative profile until corpus evidence supports auto behavior.

**Done when:** exact/near-exact primitives improve node count and curve quality without changing non-geometric artwork.

### VP-207 — Artwork-aware presets and auto profile
- Build on `crates/core/src/auto.rs` rather than adding a second unrelated classifier.
- Add profile intent such as Logo/Icon, Illustration, Line Art and Poster/Graphic.
- Choose conservative geometry tolerances per profile; never infer strong symmetry/primitive correction solely from low color count.
- Keep advanced user override and explicit Off/Original behavior.
- Ensure `Settings.simplify` (tracer speckle filter) and Vector Polish tolerance are clearly separate controls/settings.
- Do not activate a newly wired quantizer setting unless implemented and validated end-to-end.

**Done when:** automatic selection has per-class corpus evidence; user override remains predictable and persisted.

### VP-208 — Integrate pipeline and reversible preview
- Add polish as a distinct post-trace transform after path normalization and before edit/export.
- Preserve `base_svg` and separately derive `polished_svg`.
- Ensure layer recolor/hide/merge/delete edits operate on the correct stable base and are applied exactly once.
- Avoid re-polishing already polished output when users change a control; always recompute from the immutable baseline.
- Expose On/Off and quality strength/profile controls only where the UI can explain them.
- Preview before/after with the existing compare UI; avoid changing default output to aggressive settings until validated.

**Done when:** switching polish on/off is reversible and exports match the currently selected preview.

## Phase 3 — Share/export UI consolidation (P1)

VP-000 must first confirm which SVG state is the final edited output. The share workstream is otherwise independent of curve fitting and may proceed in parallel with Phases 1–2. Execute the payload builder before wiring UI actions.

### VP-300 — Implement toolbar label/order changes
- Rename Preview SVG to Preview.
- Rename Download SVG to Download.
- Place Share at the far right/end of the primary output action row.
- Preserve existing action behavior.

### VP-301 — Centralize and correct FireCraft share payloads
- Extract a pure payload/URL builder into `crates/web/src/share.rs` (or a justified equivalent) with unit tests.
- Make Copy FireCraft Link, QR and Share via Device consume the exact same builder and URL.
- Audit `compact_svg_for_share_link()`: default payload generation must use lossless minification only. Do not hide `clean_paths()` smoothing or non-zero simplification inside a share/size optimization.
- Measure payload size in UTF-8 bytes and retain the existing 500,000-byte img2svg direct-link policy unless reproducible browser tests justify a change.
- Replace the generic img2svg-home-page fallback with a typed over-limit result and a clear user-facing explanation.
- Sanitize output filenames and test the FireCraft hash import encoding/decoding contract.
- Add a source-side UTF-8 byte-length preflight for the FireCraft message bridge: reject output above FireCraft's 16 MiB limit before opening a popup, with a Download SVG alternative.
- Keep the 16 MiB bridge ceiling separate from the 500,000-byte direct-link policy and the much smaller QR encoder capacity.

**Done when:** one canonical URL is produced for every valid final SVG; it never mutates geometry or points to a landing page when the artwork cannot fit.

### VP-302 — Implement Share disclosure and copy payloads
- Follow [UI-SHARE-MENU.md](UI-SHARE-MENU.md).
- Build the disclosure with Copy, Share and FireCraft groups.
- Copy SVG from the exact final edited output.
- Generate general-purpose Copy CSS and Copy HTML as safe base64 SVG data-URI snippets; do not route these actions through gradient-only `simple_gradient()`.
- Use normal buttons in a disclosure unless the full ARIA menu keyboard/focus model is implemented.
- Surface truthful asynchronous status and failure states.

**Done when:** all copy and FireCraft actions use the canonical final output and the accessible Share disclosure follows the specified behavior.

### VP-303 — Add local QR generation, preview and download
- Evaluate `qrcodegen` first, compare with `qrcode-generator`, then select one encoder and record its version/license/WASM result.
- Generate QR Code Model 2 at error-correction M; let the encoder choose the smallest fitting version.
- Add a self-contained QR renderer with a four-module quiet zone, high-contrast modules and no embedded logo.
- Build an accessible preview dialog and Download QR SVG / Download QR PNG actions.
- Encode only the canonical FireCraft direct-import URL. Do not encode the postMessage bridge, raw SVG text or a generic site URL.
- Disable/report QR capacity failure; do not silently lower ECC or split into multiple codes.
- Keep all generation local; no hosted service, remote image, tracking or upload.

**Done when:** QR decode yields the exact canonical FireCraft URL, valid SVG/PNG artifacts are generated, and scan tests pass on representative mobile devices.

### VP-304 — Add native device sharing
- Add `Share via Device` using the Web Share API with title and the canonical FireCraft URL.
- Invoke `navigator.share()` directly from the click handler while transient user activation is available.
- Feature-detect the API and secure-context support; unsupported browsers fall back to copying the actual FireCraft link.
- Distinguish success, user cancellation (`AbortError`) and other rejections. Never swallow promise rejection or report cancellation as success.
- If no valid direct URL exists, do not share a generic page; explain why and leave Open in FireCraft/Download available.

**Done when:** supported, unsupported, cancelled and rejected flows are tested on real browsers.

### VP-305 — Compact responsive export grid
- Change the four-column grid to 5–6 columns on desktop depending on actual card width, 3 on tablet, 2 on phone.
- Reduce tile padding and gap; keep legibility, touch affordances and theme focus styles.
- Consolidate only touched CSS declarations; avoid broad stylesheet cleanup.

### VP-306 — UI testing and polish
- Test disclosure keyboard behavior, outside click, Escape, focus return, screen-reader labels, 200% zoom, tablet/mobile, light/dark themes and pop-up blocking.
- Test all clipboard actions with success, unavailable API and denied cases.
- Verify both FireCraft handoff paths with actual SVG fixtures.
- Verify QR decode/scan, native-share supported/unsupported/cancelled/rejected states, dialogs, disabled states and status announcements.
- Confirm sharing performs no upload or remote QR/service request.

**Done when:** all UI acceptance checks in [UI-SHARE-MENU.md](UI-SHARE-MENU.md) pass.

## Phase 4 — Performance, diagnostics and docs (P1)

### VP-400 — Profile and optimize
- Benchmark parse, flatten, classify, fit, topology validation and serialization separately.
- Cache intermediate flattened samples/region adjacency only within a single polish call or use a safe immutable cache.
- Avoid repeated SVG parse/serialize passes.
- Bound recursion, input sizes, segment counts and memory.
- Keep the algorithm deterministic.

### VP-401 — Metrics and output diagnostics
- Report before/after path and segment counts, nodes removed, bytes saved, max/percentile deviation, topology changes, skipped paths and duration.
- Surface only useful non-technical summary in UI; keep detailed diagnostic data available for QA/debugging.
- Never report a quality improvement when only byte size fell.

### VP-402 — Documentation
- Update README and Wiki-quality usage docs for new controls and profiles.
- Update `docs/architecture.md` and this roadmap.
- Document what the polish stage guarantees and what it deliberately leaves unchanged.
- Record benchmark environment and sample corpus provenance.

## Phase 5 — Release readiness and PR (P0 gate)

### VP-500 — Required automated checks
- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings` where target/toolchain allows; also run the repository's exact CI split commands.
- `cargo test -p img2svg-core -p img2svg-server`
- Build web target: `cargo build -p img2svg-web --target wasm32-unknown-unknown --release`
- `npm test`, JS syntax checks, and existing parity checks where applicable.
- `cargo audit` and repository CI security job.
- Confirm no unrelated build warnings or asset changes.

### VP-501 — Visual and regression sign-off
- Compare corpus source, raw trace and polished output at 100%, 200% and small thumbnail size.
- Inspect every case with topology warnings, significant boundary movement or changed component/hole count.
- No unresolved critical regression.
- Add output artifacts or a lightweight report to the PR (avoid committing large generated output unnecessarily).

### VP-502 — PR preparation
- Ensure branch is up to date with main without dropping work.
- Summarize algorithms, changed defaults, compatibility, metrics, test commands and known limitations.
- Link roadmap and validation evidence.
- Create PR against `main`; do not merge. Wait for CI and human review.

---

## Progress tracker

The agent must update this table as tasks are completed. A task is not complete because code compiles; its acceptance criteria and validation evidence must be recorded.

| ID | Status | Evidence / commit |
|---|---|---|
| VP-000–002 | In progress | Baseline recorded in `VALIDATION.md`; corpus and metrics are still outstanding. |
| VP-100–103 | In progress | SVG arc parsing now converts arcs to cubic segments; parser/fill/measurement acceptance suite remains outstanding. |
| VP-200–209 | In progress | `crates/core/src/vector_polish.rs` now contains an Off/Conservative deterministic exact-segment pass and report; curve fitting, topology analysis, region adjacency and corpus proof remain outstanding. |
| VP-300–306 | In progress | Lossless URL builder, copy payloads, QR preview/download and responsive grid are underway; disclosure grouping and browser/accessibility validation remain outstanding. |
| VP-400–402 | Not started | |
| VP-500–502 | Not started | |
