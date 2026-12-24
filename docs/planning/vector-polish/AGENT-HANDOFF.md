# Agent handoff — Vector Polish and sharing workflow

Continue from the current candidate branch and reconcile it with `main` before opening a PR. Do not assume the 2026-12-23 branch/PR instructions are current; PR #12 has merged. The current verified state and acceptance order are in [CURRENT-STATE-AUDIT-2026-12-24.md](CURRENT-STATE-AUDIT-2026-12-24.md).

## Mission

The broader repository quality, coverage, accessibility, CI/CD and tooling audit is tracked in [REPOSITORY-QUALITY-ROADMAP.md](REPOSITORY-QUALITY-ROADMAP.md). Keep its findings visible while finishing this initiative.

Continue the existing implementation; do not restart or reimplement completed work. The goal is correct, compact, genuinely editable SVG output plus a reliable, measurable conversion pipeline. Read, in order:

1. [CURRENT-STATE-AUDIT-2026-12-24.md](CURRENT-STATE-AUDIT-2026-12-24.md) — current source findings, release/CI state, remaining gaps and priority.
2. [OUTPUT-QUALITY.md](OUTPUT-QUALITY.md) — required Editable, Optimized and Cut/Plotter output contracts.
3. [ROADMAP.md](ROADMAP.md) — phased implementation and atomic tasks, including current corrective follow-ups.
4. [ARCHITECTURE.md](ARCHITECTURE.md) — pipeline contracts and module boundaries.
5. [RESEARCH.md](RESEARCH.md) — curve fitting, VTracer hierarchy, SVG semantics, performance and sharing references.
6. [VALIDATION.md](VALIDATION.md) — current-head CI result, corpus, regression tests and release gates.
7. [UI-SHARE-MENU.md](UI-SHARE-MENU.md) — Share behavior and implementation reconciliation.
8. [FINAL-AUDIT.md](FINAL-AUDIT.md) — historical planning audit only; do not use its stale source observations as current facts.

## Execution rules

- Work phase-by-phase and complete the acceptance criteria before moving forward.
- Keep each change small, testable and documented. Commit logically grouped tasks.
- Preserve original trace output and make polishing reversible.
- Keep core algorithms in Rust under `crates/core`; no heavyweight model, VAE, cloud inference or uploaded images.
- Do not rewrite Potrace or VTracer. Keep Vector Polish as an independent, deterministic stage shared by both outputs.
- The current A/a arc parser, local QR generator, canonical FireCraft URL builder, direct-import/16 MiB bridge and copy payload helpers are implemented. Re-test them; do not rebuild them unless a concrete defect is reproduced.
- Post-processing precision and Quantizer wiring were fixed upstream; keep their existing regressions passing.
- Stroke-only geometry is preserved by the current branch's min-area cleanup fix. Adaptive area measurement, hole/fill-rule semantics, and filled-open-subpath classification remain open.
- Keep the current 700 px default and 1,500 px maximum unless new corpus evidence justifies changing them. Fix the stale E2E assertion that still expects a 700 px maximum.
- Use the existing canonical, exact-byte FireCraft direct-link builder for Copy Link, QR and URL-based native Share. It currently measures the SVG payload at the 500,000-byte direct-link policy; Open in FireCraft uses the version-1 bridge above that through 16 MiB. Do not silently smooth/simplify SVG to fit a link; do not share a generic landing page for oversized artwork.
- Treat SVG File sharing and IndexedDB handoff as new follow-up work, not existing behavior. Coordinate any IndexedDB receiver work with the FireCraft repository; it is same-browser/same-origin only.
- QR codes encode the FireCraft direct hash-import URL only. They cannot use the opener-dependent postMessage bridge. Default to error-correction M, preserve a four-module quiet zone, and fail clearly when the URL cannot fit.
- Keep QR generation local; do not upload artwork or use hosted QR/short-link services.
- Do not break SVG topology, fill semantics, holes, thin strokes, colors, ordering, transparency, FireCraft import, or current export formats.
- Fix the path parser's SVG arc handling before using it as a general geometry optimizer. Never silently replace an arc with its endpoint chord.
- Add regression fixtures for every discovered defect before/with the fix.
- Keep `main` untouched. Do not reset, force-push, or overwrite concurrent work. Reconcile new upstream changes rather than discarding them.

## Required deliverables

- Tested Vector Polish engine with curve-aware simplification/fitting, topology guards, region-aware handling and quality profiles.
- Three output contracts: editable SVG with logical color-layer organization and stable IDs; safe optimized SVG; and topology-aware Cut/Plotter output.
- Current-head validation report with the latest CI failure resolved and new visual, memory and performance evidence.
- UI toolbar rename and consolidated Share disclosure, including Copy SVG/CSS/HTML, QR preview/download (SVG and PNG), Share via Device, Copy FireCraft Link and Open in FireCraft.
- Other export buttons arranged in a compact 5–6-column desktop grid with minimal padding and responsive tablet/mobile layouts.
- Updated README, architecture, usage documentation and this roadmap's progress checklist.
- Reproducible validation report with before/after artifacts, geometry metrics, visual review, test commands and performance results.
- PR against `main`, with a concise summary, risks, evidence and known limitations.

## Definition of done

All P0/P1 roadmap tasks and the scoped UI work are complete; Rust formatting, Clippy, workspace-relevant tests, web build, JS tests, CI and browser checks pass; corpus review shows no critical topology or appearance regressions; performance remains within the documented budgets. If an acceptance criterion cannot be met, stop and document the exact failure and mitigation instead of silently weakening it.

Start with the dated current audit, then verify the candidate SHA and hosted CI before each release decision. Reproduce findings before editing. Preserve the existing share/QR/FireCraft work and keep external/manual requirements explicitly marked until evidence is available. The older audit documents are historical context only.
