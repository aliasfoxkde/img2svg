# Contributing

Participation is covered by the [Code of Conduct](CODE_OF_CONDUCT.md). Report
security issues privately following [SECURITY.md](SECURITY.md), never in a
public issue.

## Prerequisites

- Rust with the `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`).
- `wasm-bindgen-cli` and `wasm-opt` (Binaryen) for the bundle assembly.
- Node.js 20+ for the legacy dashboard and scripts.
- Trunk is optional; `scripts/build-web.sh` uses it when available.

## Checks before sending a change

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p img2svg-core
```

For the legacy app: `node --check server.mjs site/app.js engine/*.mjs scripts/*.mjs`, and
`npm run check:engines` if you touched either engine (it starts its own server;
use `npm run check:wasm-parity` against an already-running one).

## Style

- Keep `crates/core` free of DOM and browser APIs; everything web-specific belongs in `crates/web`.
- Prefer measured changes: when fixing a rendering issue, state the metric you used before and
  after (path counts, seam pixels, byte size, decode coverage).
- No placeholders or stubs: unfinished paths return a clear error instead of fake output.
- Update `docs/` (including `docs/wiki/`), the Wiki, and the README when behavior or commands change.
