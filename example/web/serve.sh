#!/bin/sh
# Build the example for the browser and serve it on http://localhost:8080
# (`--release` for a smaller, faster build; `--no-serve` to only build).
# Needs once: `rustup target add wasm32-unknown-unknown` and
# `cargo install wasm-bindgen-cli --version <the wasm-bindgen version in Cargo.lock> --locked`.
set -eu
cd "$(dirname "$0")"
profile=debug
serve=1
for arg in "$@"; do
    case "$arg" in
        --release) profile=release ;;
        --no-serve) serve=0 ;;
        *) echo "unknown option: $arg" >&2; exit 2 ;;
    esac
done
flag=""
[ "$profile" = release ] && flag="--release"
cargo build -p gpui-arabic-example --target wasm32-unknown-unknown $flag
wasm-bindgen --target web --no-typescript --out-dir pkg \
    "../../target/wasm32-unknown-unknown/$profile/gpui-arabic-example.wasm"
if [ "$serve" = 1 ]; then
    echo "Open http://localhost:8080"
    exec python3 -m http.server 8080
fi
