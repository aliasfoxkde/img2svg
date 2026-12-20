#!/usr/bin/env bash
# Build the CSR web app into crates/web/dist.
set -euo pipefail
cd "$(dirname "$0")/../crates/web"
exec trunk build --release --public-url ./
