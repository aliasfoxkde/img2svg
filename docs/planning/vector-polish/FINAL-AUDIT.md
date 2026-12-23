# Original planning audit — Vector Polish and sharing workflow

> **Historical snapshot; superseded on 2026-12-23.** This document records findings from before the implementation landed. Several observations below are no longer true (notably SVG arc handling, FireCraft share URL construction, bridge preflight and Web Share error handling). Do not use it as the current source audit. See [CURRENT-STATE-AUDIT-2026-12-23.md](CURRENT-STATE-AUDIT-2026-12-23.md) for current code findings and [OUTPUT-QUALITY.md](OUTPUT-QUALITY.md) for output contracts.

## Purpose and status

This was the final planning audit before the implementation branch was built out. The implementation branch now contains product code, test coverage, the CLI/API/MCP interfaces, and the local QR/FireCraft sharing implementation. Current branch and CI status are recorded in CURRENT-STATE-AUDIT-2026-12-23.md.

## 1. Confirmed source findings

### Sharing implementation

1. `crates/web/src/main.rs` currently places Share controls in a permanently visible section rather than an anchored disclosure. The output row still says `Preview SVG` and `Download SVG`.
2. The current generic Share handler builds the FireCraft URL when the compact payload is within the img2svg limit, but substitutes `https://aliasfoxkde.github.io/img2svg/` when it is too large. That fallback does not contain the current artwork and must not be treated as a successful share.
3. `share_link()` feature-detects `navigator.share` and awaits its promise, but only handles the fulfilled case. Rejection/cancellation is not surfaced distinctly. The unsupported-API path copies the URL; the native-share error path currently has no robust fallback/status behavior.
4. FireCraft URL construction is duplicated in the Copy Link and Share click handlers. Centralize it so the two actions, QR and native Share cannot drift.
5. `compact_svg_for_share_link()` first minifies, then calls `clean_paths()` with smoothing enabled and, on the next fallback, a non-zero simplification tolerance. Those calls can modify path geometry. This is a correctness concern: the default share payload should be semantically identical to the final output. Use lossless minification by default; any lossy payload optimization must be explicit and opt-in.
6. The current img2svg direct-link policy is 500,000 compacted SVG bytes. FireCraft's current `app/src/external_import.rs` documents an independent maximum external import size of 16 MiB and supports both hash import and a version-1 opener/message bridge. These are three different limits/mechanisms; do not conflate them.
7. The current `open_in_firecraft()` bridge path sends the full SVG string but does not visibly preflight FireCraft's 16 MiB byte ceiling. FireCraft returns without queuing/acknowledging an oversized payload, so img2svg can wait until its bridge timeout. Add a source-side UTF-8 byte-length guard before opening the popup.

### SVG and geometry

1. `crates/core/src/svg.rs` accepts `A/a` syntax but currently emits a straight `Segment::Line` to the arc endpoint. This silently changes a real elliptical arc into its chord. Fix this before applying a general geometry optimizer.
2. `keep_large_subpaths()` estimates area using collected segment endpoints. Endpoint-only polygon area is not reliable for cubic curves and can misclassify subpaths.
3. `simplify_segments()` runs Ramer–Douglas–Peucker on line runs. Existing cubic segments are not generally fitted/merged by this path.
4. `smooth_segments()` rounds line runs; it does not provide a curve-aware quality optimizer for existing cubic geometry.
5. `preprocess::prepare()` applies Gaussian blur using `settings.cleanup * 0.3`. Treat this as an existing preprocessing behavior to measure, not as proof that all noise has been handled without corner damage.
6. The existing CSS/HTML download implementation in `crates/core/src/export.rs` handles a single linear or radial gradient and deliberately rejects ordinary path-based SVG. Copy CSS/HTML actions must be implemented as a separate data-URI embedding behavior without changing this established download contract.

### UI and maintainability

- `crates/web/src/main.rs` was 3,170 lines in the inspected snapshot. Keep the UI component thin and isolate pure share payload/filename/QR functions in a small `crates/web/src/share.rs` module (or a better justified local module).
- `crates/web/styles.css` uses a four-column `.export-grid` and `10px 8px` export tile padding. It also contains repeated `.share-row` and `.firecraft-btn` rules; consolidate only touched selectors.
- Do not use this initiative as an excuse for a broad main.rs, CSS, legacy-app or architecture rewrite. Separate independently testable changes.

## 2. QR and device-share decisions

### QR payload

A QR code is not a way to transport arbitrary SVG bytes under the current import protocol. It encodes a URL. For this product, the useful URL is the existing FireCraft direct hash-import URL, including its base64url SVG payload and import name.

Do not encode `#import=postmessage`: that route requires a live opener window and message handshake, which a scanned QR on another device does not have. Do not encode only the img2svg home page: it loses the artwork. Do not upload the SVG to a remote QR provider or link-shortening service.

QR capacity is far below the 500 KB direct-link policy. DENSO's QR Code Model 2 overview lists 40 versions, up to 2,953 bytes in byte mode at level L, with less capacity at stronger error-correction levels. The full URL consumes part of that capacity before its embedded artwork. Let the actual encoder determine fit at the selected level; do not invent a universal character limit.

Use error-correction M by default, smallest fitting version, a four-module quiet zone, high contrast, and no logo overlay. If the exact direct-import URL does not fit, disable QR generation with a clear message. Keep a single-symbol URL contract; do not introduce multi-symbol Structured Append without a corresponding FireCraft import feature.

### Native share

Add `Share via Device` using `navigator.share` and the same canonical FireCraft direct URL. The API is not universally available, requires a secure context on supported browsers, and needs transient user activation. The action must be invoked directly by a real click. Unsupported-browser fallback should copy the actual FireCraft link; cancellation must not be reported as success.

### Encoder recommendation

Evaluate Nayuki's `qrcodegen` Rust crate first: the upstream project documents a pure-Rust implementation, MIT license, all 40 QR versions and four error-correction levels, with raw module access suitable for custom SVG/PNG rendering. It is small and avoids a JavaScript package/runtime dependency. Compare its current version/API and WASM build behavior against the current `qrcode-generator` crate before pinning a dependency. Select one implementation, record its license, and test it under the real web target; do not add two encoders.

## 3. Final architecture decisions

1. **Immutable source output:** retain the raw tracer output as the source of truth. Derive polished SVG from that baseline; never re-polish an already polished result.
2. **Correctness before optimization:** parser/fill semantics and measurement primitives are prerequisites for geometry changes.
3. **Conservative default:** Vector Polish starts Off or conservative/preview-only until corpus evidence demonstrates safe defaults. A lower path count is not a quality result by itself.
4. **Topology-first:** if a case cannot be validated, skip it and preserve raw geometry. Shared-region fitting must be staged; do not independently fit adjacent color boundaries and create seams.
5. **Share source of truth:** Copy SVG/CSS/HTML and all FireCraft sharing routes consume the same final edited SVG.
6. **One payload builder:** construct a single lossless FireCraft direct-import URL with typed outcomes. QR and native Share must reuse it.
7. **No silent lossy link compaction:** default URL compaction is formatting/minification only. If lossless output exceeds the link limit, refuse the direct link and offer the correct alternative.
8. **Separate transport contracts:** the 500,000-byte img2svg direct URL cutoff, QR encoder capacity, and FireCraft 16 MiB postMessage/import limit are distinct. A message bridge is only available from the currently open source app. Preflight the 16 MiB bridge maximum before opening the popup.
9. **Local-only sharing:** QR generation, CSS/HTML payloads and link construction run client-side. No uploads, tracking, hosted QR images or external shortener.
10. **Thin UI:** place pure functions and tests outside the 3,170-line app entry point. Keep JS/browser API integration close to the UI layer.
11. **Preserve current downloads:** existing CSS/HTML gradient export and all other output formats remain unchanged unless a separate task adds tests and compatibility evidence.
12. **No speculative ML:** do not add a VAE, diffusion model, or cloud inference to solve geometric invariants that can be tested deterministically.

## 4. Implementation ordering and phase gates

| Workstream | Must precede | Gate |
|---|---|---|
| Baseline, source audit and corpus | Everything | Current code/test baseline and known defects recorded |
| SVG parser, arc and fill correctness | Vector Polish engine | Geometry round-trip tests prove no silent arc/fill loss |
| Flattening, measurement and topology tests | Curve fitting/cleanup | Bounded error and topology fixtures pass |
| Curve fitting and existing-cubic reduction | UI default enablement | Per-class visual and numeric evidence; conservative fallback |
| Canonical final-output selection and FireCraft URL builder | Copy Link, QR, native Share | Lossless URL tests and FireCraft protocol tests |
| QR encoder and renderer | QR dialog/export | Capacity, matrix, SVG/PNG, scanning tests pass |
| Native Web Share | Share via Device | supported, unsupported, cancelled and rejected paths tested |
| Dropdown, dialog and responsive export grid | Release | keyboard/screen-reader/viewport tests pass |
| Full corpus, performance and PR evidence | Merge consideration | no critical regressions; reproducible evidence in PR |

The sharing workstream can proceed independently of curve fitting after VP-000 confirms the current final-output data contract. Do not block the share UX on the geometry optimizer, and do not let UI work bypass parser/topology gates for the geometry workstream.

## 5. Specific scope exclusions

- No server-side upload, cloud storage, permanent hosted share links, URL shortener, analytics, QR tracking or third-party QR generation.
- No multi-QR/structured-append protocol.
- No arbitrary user-controlled QR colors, gradients, embedded logos or low-contrast styles in the first release.
- No changes to FireCraft message protocol, origin, version, or 16 MiB cap.
- No broad CSS cleanup, legacy site migration, or unrelated refactor.
- No default-on aggressive geometry cleanup without corpus proof.
- No silent sharing of a generic home page when the actual artwork cannot fit.

## 6. Definition of ready for implementation

Before coding, the implementation agent must verify current branch/main SHAs; inspect the relevant FireCraft source; prove which app state is the final edited SVG; re-check all line-level findings; capture current test/build/CI results; and write a short baseline report. Then execute the atomic task checklist in `ROADMAP.md`, using the acceptance gates in `VALIDATION.md`.
