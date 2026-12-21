# Agent handoff — Vector Polish and sharing workflow

Work on branch `feat/vector-polish-and-share-workflow`. Open a PR against `main` only after implementation, validation and documentation are complete. Do not merge it.

## Mission

The broader repository quality, coverage, accessibility, CI/CD and tooling audit is tracked in [REPOSITORY-QUALITY-ROADMAP.md](REPOSITORY-QUALITY-ROADMAP.md). Keep its findings visible while finishing this initiative.

Implement the full plan in this directory. The goal is cleaner, human-quality editable SVG geometry plus the specified compact export/share UI. Read, in order:

1. [FINAL-AUDIT.md](FINAL-AUDIT.md) — final critique, confirmed code findings, QR/share design decisions, constraints and workstream dependencies.
2. [ROADMAP.md](ROADMAP.md) — required phases and atomic tasks.
3. [ARCHITECTURE.md](ARCHITECTURE.md) — contracts and implementation boundaries.
4. [RESEARCH.md](RESEARCH.md) — algorithm choices, QR standards and primary references.
5. [VALIDATION.md](VALIDATION.md) — tests, corpus and release gates.
6. [UI-SHARE-MENU.md](UI-SHARE-MENU.md) — exact UI behavior and acceptance criteria.

## Execution rules

- Work phase-by-phase and complete the acceptance criteria before moving forward.
- Keep each change small, testable and documented. Commit logically grouped tasks.
- Preserve original trace output and make polishing reversible.
- Keep core algorithms in Rust under `crates/core`; no heavyweight model, VAE, cloud inference or uploaded images.
- Do not rewrite Potrace or VTracer. Add Vector Polish as an independent, deterministic stage shared by both outputs.
- Use one canonical, lossless FireCraft direct-link builder for Copy Link, QR and native Share. Do not silently smooth/simplify SVG to fit a link; do not share a generic landing page for oversized artwork.
- QR codes encode the FireCraft direct hash-import URL only. They cannot use the opener-dependent postMessage bridge. Default to error-correction M, preserve a four-module quiet zone, and fail clearly when the URL cannot fit.
- Keep QR generation local; do not upload artwork or use hosted QR/short-link services.
- Do not break SVG topology, fill semantics, holes, thin strokes, colors, ordering, transparency, FireCraft import, or current export formats.
- Fix the path parser's SVG arc handling before using it as a general geometry optimizer. Never silently replace an arc with its endpoint chord.
- Add regression fixtures for every discovered defect before/with the fix.
- Keep `main` untouched. Do not reset, force-push, or overwrite concurrent work. Reconcile new upstream changes rather than discarding them.

## Required deliverables

- Tested Vector Polish engine with curve-aware simplification/fitting, topology guards, region-aware handling and quality profiles.
- UI toolbar rename and consolidated Share disclosure, including Copy SVG/CSS/HTML, QR preview/download (SVG and PNG), Share via Device, Copy FireCraft Link and Open in FireCraft.
- Other export buttons arranged in a compact 5–6-column desktop grid with minimal padding and responsive tablet/mobile layouts.
- Updated README, architecture, usage documentation and this roadmap's progress checklist.
- Reproducible validation report with before/after artifacts, geometry metrics, visual review, test commands and performance results.
- PR against `main`, with a concise summary, risks, evidence and known limitations.

## Definition of done

All P0/P1 roadmap tasks and the scoped UI work are complete; Rust formatting, Clippy, workspace-relevant tests, web build, JS tests, CI and browser checks pass; corpus review shows no critical topology or appearance regressions; performance remains within the documented budgets. If an acceptance criterion cannot be met, stop and document the exact failure and mitigation instead of silently weakening it.

Start by reading FINAL-AUDIT.md, verifying the branch head and re-reviewing current img2svg and FireCraft source. Re-confirm the final edited SVG data flow, current share compaction behavior, QR encoder API/license and Web Share browser behavior. The line numbers and code observations in this plan are a planning snapshot, not immutable truth.
