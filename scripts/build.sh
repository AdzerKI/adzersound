#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-gnu
cargo fmt --check
cargo clippy --quiet --locked --target "$target" -- -D warnings
cargo test --quiet --locked --lib
cargo build --quiet --release --locked --target "$target"
echo "${CARGO_TARGET_DIR:-target}/$target/release/AdzerSound.exe"
