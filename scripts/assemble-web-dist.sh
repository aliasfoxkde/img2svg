#!/usr/bin/env bash
# Assemble crates/web/dist from the compiled release wasm.
# Trunk does this in CI; this script is the offline/local equivalent.
set -euo pipefail
cd "$(dirname "$0")/.."

DIST=crates/web/dist
WASM=target/wasm32-unknown-unknown/release/img2svg-web.wasm
if [ ! -f "$WASM" ]; then
  echo "missing $WASM - run: cargo build -p img2svg-web --target wasm32-unknown-unknown --release" >&2
  exit 1
fi

rm -rf "$DIST"
mkdir -p "$DIST"
wasm-bindgen "$WASM" --out-dir "$DIST" --target web --no-typescript
cp crates/web/styles.css crates/web/manifest.webmanifest crates/web/icon.svg crates/web/sw.js "$DIST/"
cp -r crates/web/fonts crates/web/samples "$DIST/"
if [ -d crates/web/jxl-decode ]; then
  cp -r crates/web/jxl-decode "$DIST/jxl-decode"
fi

cat > "$DIST/index.html" <<'HTML'
<!doctype html>
<html lang="en" class="dark">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="theme-color" content="#0c0a09">
  <link rel="icon" href="./icon.svg">
  <link rel="icon" href="./icon.svg">
  <link rel="manifest" href="./manifest.webmanifest">
  <title>Image to Vector</title>
  <link rel="stylesheet" href="./styles.css">
</head>
<body>
  <script type="module">
    let jxlDecoder = null;
    // On demand: the JPEG XL decoder is its own wasm module.
    // The version query keeps glue and binary from being pinned by HTTP cache.
    const jxlVersion = "1";
    window.decodeJxl = async (bytes) => {
      jxlDecoder ??= import(`./jxl-decode/jxl_decode_wasm.js?v=${jxlVersion}`).then(async (module) => {
        await module.default(new URL(`./jxl-decode/jxl_decode_wasm_bg.wasm?v=${jxlVersion}`, location.href).href);
        return module.decode_jxl;
      });
      const decode = await jxlDecoder;
      const decoded = decode(bytes);
      const result = { width: decoded.width, height: decoded.height, data: decoded.data };
      decoded.free();
      return result;
    };
  </script>
  <script type="module">
    import init from './img2svg-web.js';
    init();
  </script>
</body>
</html>
HTML

if command -v wasm-opt >/dev/null 2>&1; then
  # Binaryen 132 output is only valid for WebKit with these explicit feature flags.
  wasm-opt -Oz --enable-bulk-memory --enable-reference-types --enable-sign-ext \
    --enable-mutable-globals --enable-multivalue --enable-nontrapping-float-to-int \
    -o "$DIST/img2svg-web_bg.wasm" "$DIST/img2svg-web_bg.wasm"
  echo "wasm-opt applied"
fi
echo "Assembled $DIST"
