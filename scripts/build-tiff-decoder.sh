#!/usr/bin/env bash
# Rebuild the browser TIFF decoder wasm module into site/vendor/tiff-decode.
set -euo pipefail
cd "$(dirname "$0")/.."
rustup target add wasm32-unknown-unknown >/dev/null 2>&1 || true
cargo build --manifest-path tools/tiff-decode/Cargo.toml --target wasm32-unknown-unknown --release
mkdir -p site/vendor/tiff-decode
wasm-bindgen tools/tiff-decode/target/wasm32-unknown-unknown/release/tiff_decode_wasm.wasm \
  --out-dir site/vendor/tiff-decode --target web --no-typescript
echo "Built site/vendor/tiff-decode/."
