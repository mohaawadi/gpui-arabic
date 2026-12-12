#!/bin/sh
# Build the example for the browser and serve it on http://127.0.0.1:8765 (PORT=... for another)
# (`--release` for a smaller, faster build; `--no-serve` to only build). Not localhost:8080:
# other local apps (llama.cpp's web UI) leave a service worker there that keeps serving them.
# Needs once: `rustup target add wasm32-unknown-unknown` and
# `cargo install wasm-bindgen-cli --version <the wasm-bindgen version in Cargo.lock> --locked`.
set -eu
cd "$(dirname "$0")"
port=${PORT:-8765}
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
    echo "Open http://127.0.0.1:$port"
    exec python3 -m http.server "$port" --bind 127.0.0.1
fi
