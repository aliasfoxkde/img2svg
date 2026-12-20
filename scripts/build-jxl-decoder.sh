#!/usr/bin/env bash
# Rebuild the on-demand JPEG XL decoder into crates/web/jxl-decode.
set -euo pipefail
cd "$(dirname "$0")/.."
rustup target add wasm32-unknown-unknown >/dev/null 2>&1 || true
cargo build -p jxl-decode-wasm --target wasm32-unknown-unknown --release
mkdir -p crates/web/jxl-decode
wasm-bindgen target/wasm32-unknown-unknown/release/jxl_decode_wasm.wasm \
  --out-dir crates/web/jxl-decode --target web --no-typescript
echo "Built crates/web/jxl-decode/."
