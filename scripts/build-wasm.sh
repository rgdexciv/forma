#!/bin/bash
# Compile forma-core to WebAssembly (run inside WSL/Linux).
#   pkg (JS glue + .d.ts) -> apps/web/src/wasm/pkg
#   .wasm binary          -> apps/web/public/wasm (served as a static file)
set -e
source ~/.cargo/env 2>/dev/null || true
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$HOME/.cache/forma-target}
wasm-pack build crates/forma-core --target web --release --out-dir ../../apps/web/src/wasm/pkg --out-name forma_core --no-pack
mkdir -p apps/web/public/wasm
cp apps/web/src/wasm/pkg/forma_core_bg.wasm apps/web/public/wasm/forma_core_bg.wasm
rm -f apps/web/src/wasm/pkg/.gitignore
ls -la apps/web/src/wasm/pkg apps/web/public/wasm
