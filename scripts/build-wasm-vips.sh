#!/usr/bin/env bash
# Build wasm-vips (libvips compiled to WebAssembly) from source and vendor the
# static bundle into site/vendor/wasm-vips.
#
# Requires Docker. Dependencies are built inside the container, so the host
# only needs git and Docker. Set DOCKER_CONTEXT to pick a daemon when the
# default Docker context is remote (bind mounts resolve on the daemon host).
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
VERSION=${WASM_VIPS_VERSION:-v0.0.20}
BUILD_DIR=${WASM_VIPS_BUILD_DIR:-/tmp/wasm-vips-build}
DOCKER=${DOCKER:-docker}
DOCKER_CONTEXT=${DOCKER_CONTEXT:-}
CONTEXT_ARGS=()
[ -n "$DOCKER_CONTEXT" ] && CONTEXT_ARGS=(--context "$DOCKER_CONTEXT")

# JXL, AVIF and UltraHDR are disabled for build time; SVG (resvg), PNG, JPEG,
# WebP, TIFF and GIF stay enabled. Add flags here if full parity is needed.
BUILD_FLAGS=(--disable-jxl --disable-avif --disable-uhdr)

if [ ! -d "$BUILD_DIR/.git" ]; then
  git clone --depth 1 --branch "$VERSION" https://github.com/kleisauke/wasm-vips.git "$BUILD_DIR"
else
  git -C "$BUILD_DIR" fetch --depth 1 origin "refs/tags/$VERSION"
  git -C "$BUILD_DIR" checkout --detach FETCH_HEAD
fi

"$DOCKER" "${CONTEXT_ARGS[@]}" build -t "wasm-vips-build:$VERSION" "$BUILD_DIR"
"$DOCKER" "${CONTEXT_ARGS[@]}" run --rm -v "$BUILD_DIR:/src" -w /src "wasm-vips-build:$VERSION" ./build.sh "${BUILD_FLAGS[@]}"

VENDOR="$ROOT/site/vendor/wasm-vips"
mkdir -p "$VENDOR"
cp "$BUILD_DIR"/lib/{vips.js,vips-es6.js,vips-node.js,vips-node.mjs,vips.wasm,vips.d.ts} "$VENDOR/"
# Side modules: resvg handles SVG load/export; heif and jxl only exist when enabled.
for module in "$BUILD_DIR"/lib/vips-*.wasm; do [ -e "$module" ] && cp "$module" "$VENDOR/"; done
cp "$BUILD_DIR"/{LICENSE,THIRD-PARTY-NOTICES.md,versions.json} "$VENDOR/"

echo "Vendored wasm-vips $VERSION into $VENDOR"
