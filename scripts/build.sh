#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-gnu
built=$(realpath -m "${CARGO_TARGET_DIR:-target}")
parts=$built/parts
log=$built/build.json
installer=$built/AdzerSound-Setup.exe
mkdir -p "$built"
cargo fmt --check
cargo clippy --quiet --locked --target "$target" -- -D warnings &
clippy=$!
cargo test --quiet --locked --lib >&2 &
tests=$!
cargo build --quiet --release --locked --target "$target" --message-format json-render-diagnostics > "$log" &
program=$!
scripts/parts.sh "$parts" &
supply=$!
failed=
for step in "$clippy" "$tests" "$program" "$supply"; do
  wait "$step" || failed=1
done
[ -z "$failed" ]
drawings=$(jq -r 'select(.reason == "build-script-executed" and (.package_id | contains("adzersound"))) | .out_dir' "$log")
version=$(cargo metadata --locked --no-deps --format-version 1 | jq -r '.packages[0].version')
NSISDIR=$parts/nsis "$parts/makensis" -V2 -WX -INPUTCHARSET UTF8 -DVERSION="$version" \
  -DPROGRAM="$built/$target/release/AdzerSound.exe" -DCABLE="$parts/cable" \
  -DICON="$drawings/1.ico" -DSIDE="$drawings/side.bmp" -DOUTPUT="$installer" installer/setup.nsi >&2
echo "$installer"
