#!/usr/bin/env bash
# Builds playground/sapp.wasm, the Sapp command compiled to WebAssembly.
# Then serve the folder, for example: python3 -m http.server -d playground
set -euo pipefail
cd "$(dirname "$0")/.."
rustup target add wasm32-wasip1
export RUSTFLAGS="-C link-arg=-zstack-size=16777216"
export CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_PROFILE_RELEASE_STRIP=symbols
cargo build --release --locked --target wasm32-wasip1 -p sapp_cli
cp target/wasm32-wasip1/release/sapp.wasm playground/sapp.wasm
mkdir -p playground/examples
cp examples/*.sapp playground/examples/
