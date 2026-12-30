#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-gnu
cargo fmt --check
cargo clippy --quiet --locked --target "$target" -- -D warnings &
clippy=$!
cargo test --quiet --locked --lib >&2 &
tests=$!
cargo build --quiet --release --locked --target "$target" &
program=$!
failed=
for step in "$clippy" "$tests" "$program"; do
  wait "$step" || failed=1
done
[ -z "$failed" ]
echo "${CARGO_TARGET_DIR:-target}/$target/release/AdzerSound.exe"
