# Agent handoff — Vector Polish and sharing workflow

Work on branch `feat/vector-polish-and-share-workflow`. Open a PR against `main` only after implementation, validation and documentation are complete. Do not merge it.

## Mission

Implement the full plan in this directory. The goal is cleaner, human-quality editable SVG geometry plus the specified compact export/share UI. Read, in order:

1. [ROADMAP.md](ROADMAP.md) — required phases and atomic tasks.
2. [ARCHITECTURE.md](ARCHITECTURE.md) — contracts and implementation boundaries.
3. [RESEARCH.md](RESEARCH.md) — algorithm choices and primary references.
4. [VALIDATION.md](VALIDATION.md) — tests, corpus and release gates.
5. [UI-SHARE-MENU.md](UI-SHARE-MENU.md) — exact UI behavior and acceptance criteria.

## Execution rules

- Work phase-by-phase and complete the acceptance criteria before moving forward.
- Keep each change small, testable and documented. Commit logically grouped tasks.
- Preserve original trace output and make polishing reversible.
- Keep core algorithms in Rust under `crates/core`; no heavyweight model, VAE, cloud inference or uploaded images.
- Do not rewrite Potrace or VTracer. Add Vector Polish as an independent, deterministic stage shared by both outputs.
- Do not break SVG topology, fill semantics, holes, thin strokes, colors, ordering, transparency, FireCraft import, or current export formats.
- Fix the path parser's SVG arc handling before using it as a general geometry optimizer. Never silently replace an arc with its endpoint chord.
- Add regression fixtures for every discovered defect before/with the fix.
- Keep `main` untouched. Do not reset, force-push, or overwrite concurrent work. Reconcile new upstream changes rather than discarding them.

## Required deliverables

- Tested Vector Polish engine with curve-aware simplification/fitting, topology guards, region-aware handling and quality profiles.
- UI toolbar rename and consolidated Share dropdown, including Copy SVG/CSS/HTML, Copy FireCraft Link and Open in FireCraft.
- Other export buttons arranged in a compact 5–6-column desktop grid with minimal padding and responsive tablet/mobile layouts.
- Updated README, architecture, usage documentation and this roadmap's progress checklist.
- Reproducible validation report with before/after artifacts, geometry metrics, visual review, test commands and performance results.
- PR against `main`, with a concise summary, risks, evidence and known limitations.

## Definition of done

All P0/P1 roadmap tasks and the scoped UI work are complete; Rust formatting, Clippy, workspace-relevant tests, web build, JS tests, CI and browser checks pass; corpus review shows no critical topology or appearance regressions; performance remains within the documented budgets. If an acceptance criterion cannot be met, stop and document the exact failure and mitigation instead of silently weakening it.

Start by verifying the branch head and reviewing current source files. The line numbers and code observations in this plan are a planning snapshot, not immutable truth.
