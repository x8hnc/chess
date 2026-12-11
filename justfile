build-wasm:
    cargo build --release --target wasm32-unknown-unknown --lib

build:
    cargo build --release
