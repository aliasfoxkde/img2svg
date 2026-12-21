# Vector Polish — validation strategy and acceptance thresholds

## 1. Validation philosophy

The goal is not just fewer paths or smaller SVGs. A successful result should have simpler geometry while remaining visually faithful and topologically correct.

Every change must be evaluated against:
1. geometric deviation;
2. topology and region integrity;
3. visual quality at multiple scales;
4. complexity reduction;
5. runtime and memory.

Do not merge based on unit tests alone.

## 2. Baseline before implementation

Record:
- current main SHA / branch creation SHA;
- Rust and target toolchain versions;
- current workspace test counts and exact CI commands;
- web build status;
- corpus commit/sample manifest;
- raw trace path/subpath/line/cubic counts and SVG bytes;
- trace and render time.

Do not trust historical test counts in old roadmap notes; run current commands.

## 3. Test corpus

Each artwork category must include at least two independent inputs where practical.

| Category | Required cases | Critical invariants |
|---|---|---|
| Logo/icon | flat 1–6 color, sharp corners, round marks | corner location, symmetry not forced, hole preservation |
| Poster/graphic | multicolor hard-edged regions | palette stability, shared boundaries, layer order |
| Flat illustration | clean curves, several fills | clean Béziers, no seams |
| Shaded illustration | gradients/soft details | don't quantize away gradients or over-simplify regions |
| Line art | thin strokes, closed loops, open strokes | no dropped open paths, no collapsed lines |
| Noisy scan | small flecks and rough contours | remove noise without erasing intentional details |
| Organic illustration | irregular contours | preserve organic variation, avoid primitive snapping |
| Topology stress | holes, nested shapes, narrow necks, near-touching regions | component/hole count and containment unchanged |
| Transparency | alpha edges and transparent background | no dark halos or unintended fills |
| Small/large viewBox | tiny shapes and large coordinate spans | scale-aware tolerance and numeric stability |

Include current `samples/` and `crates/web/samples/` where they are the intended shipped corpus. Keep licensing/provenance metadata intact.

## 4. Unit and property tests

### Path parser/serializer
- Every supported command: M/m, L/l, H/h, V/v, C/c, S/s, Q/q, T/t, A/a, Z/z.
- Repeated coordinate groups; negative numbers; decimals; scientific notation; adjacent signs; empty input; malformed/truncated sequences.
- Arc edge cases: zero radii; same start/end; large and small arc flags; sweep both directions; rotation; radii correction; relative coordinates.
- Round-trip by comparing sampled geometry, not only string equality.
- No unsupported command may silently become a line or disappear.

### Geometry
- Flat line; collinear points; near-straight curves; shallow arcs; high curvature; inflection; cusp; loop; repeated points; zero-length segments.
- Open and closed subpaths.
- Multiple subpaths and holes.
- Corner anchors remain fixed within epsilon.
- Smooth-run joins satisfy the specified tangent continuity.
- Fit errors are bounded in both directions.
- Fit output deterministic across repeated runs.

### Topology
- No added/removed connected components.
- No added/removed holes.
- No new self-intersections.
- No winding/fill-rule inversion.
- No collapsed neck or lost narrow gap.
- Neighboring regions remain edge-matched within a strict seam tolerance.
- If topology cannot be proven for an unsupported case, polish must skip that case.

### Cleanup
- Open strokes are never removed solely because enclosed area is zero.
- Small closed noise islands are removed only under explicit policy.
- Small intentional details survive the logo/illustration corpus.
- Cubic area estimation is validated against high-resolution numerical integration or known analytic cases.

### UI
- Copy SVG / CSS / HTML success, failure and denied clipboard access.
- Copy CSS works for normal path-based SVGs and gradient SVGs.
- Copy HTML safely encodes filenames and SVG data.
- Oversized FireCraft Link is rejected with a clear message; Open in FireCraft still uses the large payload bridge.
- FireCraft direct hash and postMessage integration both work with a known sample.
- Menu trigger, Escape, Tab, outside click, focus return, keyboard and screen reader semantics.
- Preview, download, all other export formats and status feedback remain functional.

## 5. Geometry quality gates

These are initial conservative engineering gates. If the agent proposes different values, it must document why and support the change with corpus evidence before adopting them.

- **Symmetric boundary error:** default profile target max sampled deviation <= 0.75 document units at a 1000-unit longest viewBox edge; use percentile error too, not just max.
- **Protected anchors:** maximum displacement <= 0.25 document units, unless a profile explicitly permits greater displacement and tests justify it.
- **Topology:** zero unapproved component-count, hole-count, fill-rule, self-intersection or region-adjacency changes.
- **Shared boundaries:** paired edges must remain coincident within 0.1 document units after common-boundary reconstruction; otherwise skip that region pair.
- **Output complexity:** demonstrate a meaningful reduction on noisy/stair-stepped cases (target >=20% fewer curve/line segments on a majority of those fixtures) without forcing reductions on already clean art.
- **Clean inputs:** no material increase in complexity or visible degradation; no-op or near-no-op is acceptable.
- **Determinism:** repeated output bytes must match for the same build/input/options.

The max-error threshold must be measured after viewBox normalization. It is not a promise that every artwork should be modified.

## 6. Visual review procedure

For every corpus input, save or generate:
- source raster;
- original tracer output;
- polished output;
- absolute or exaggerated difference view;
- metrics summary.

Review at:
- 100% native output scale;
- 200% zoom for edge defects;
- thumbnail size for visual hierarchy and shape recognition.

Check specifically:
- logos: brand silhouette, corner fidelity, counters/holes;
- line art: stroke continuity and preserved thin gaps;
- illustrations: organic form and important internal details;
- multicolor: seams, overlaps, edge ownership, layer order;
- small details: no accidental deletion or closure.

A reviewer should be able to toggle raw/polished versions easily. Do not sign off solely on a numeric score.

## 7. Performance gates

Benchmark on a recorded machine/toolchain and include:
- 500 px, 900 px and 1500 px longest-edge images;
- low- and high-complexity outputs;
- 1, 8, 32 and 128 paths/subpaths where fixtures allow;
- both Potrace and VTracer generated SVGs.

Initial target:
- median Vector Polish latency below 250 ms for a typical 900 px simple/medium graphic;
- 95th percentile below 1 s for typical 900 px inputs;
- no unbounded recursion or pathological quadratic blow-up on large/noisy paths;
- memory remains bounded and does not duplicate large input buffers unnecessarily.

These are targets, not excuses to degrade geometry. If not met, profile and optimize before enabling polish by default.

## 8. Build and test gates

Run the exact repository CI commands as they exist on the branch. At minimum:

```sh
cargo fmt --all --check
cargo clippy -p img2svg-core -p img2svg-server --all-targets -- -D warnings
cargo clippy -p img2svg-web --target wasm32-unknown-unknown -- -D warnings
cargo test -p img2svg-core -p img2svg-server
cargo build -p img2svg-web --target wasm32-unknown-unknown --release
npm ci
npm test
```

Also run:
- existing JavaScript syntax checks from `.github/workflows/ci.yml`;
- `cargo audit`;
- `npm audit --omit=dev` (report existing advisories honestly);
- `npm run check:engines` / `npm run check:wasm-parity` when legacy engine files are touched or parity is part of CI;
- browser tests/manual checks for the web UI.

Do not claim that a build/test passed unless it was actually run. Include exact output, CI run links or logs in the PR.

## 9. PR evidence template

The final PR should include:

- Branch/base SHAs.
- Phase/task checklist and key commit list.
- Before/after corpus summary (counts, SVG size, max/p95 deviation, topology result, runtime).
- A small set of representative source/raw/polished comparisons.
- Commands run and pass/fail state.
- UI screenshots or screen recording at desktop and mobile widths.
- FireCraft integration test result.
- Known unsupported SVG cases and fallback behavior.
- Any default setting changes and why they are safe.
