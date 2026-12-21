## Summary

<!-- What changes, and why? Link the issue: Fixes #123 -->

## Type of change

- [ ] Bug fix
- [ ] New feature
- [ ] Refactor or cleanup
- [ ] Documentation
- [ ] Build, CI, or tooling

## How it was tested

<!-- Commands run, samples used, and before/after metrics for rendering changes. -->

- [ ] `cargo fmt --all --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test -p img2svg-core`
- [ ] `node --check` on changed JavaScript
- [ ] `npm run check:wasm-parity` with `npm start` running (engine changes)
- [ ] Manual browser check (attach a screenshot for UI changes)

## Checklist

- [ ] No placeholders, stubs, or fake fallbacks; unfinished paths return a clear error.
- [ ] `crates/core` stays free of DOM and browser APIs.
- [ ] README, `docs/`, or the Wiki updated when behavior, commands, or settings changed.
- [ ] No unrelated formatting or generated-file churn.
- [ ] Sample images and other assets have provenance and license information.

## Screenshots or output

<!-- Before/after images, SVG sizes, path counts, or terminal output. -->
