#!/bin/sh
set -eu
parts=$1
nsis=3.13
mkdir -p "$parts"
cd "$parts"

fetch() {
  [ -e "$1" ] || curl -fsSL --retry 5 --retry-all-errors --max-time 120 -o "$1" "$2"
  echo "$3  $1" | sha256sum --check --quiet >&2
}

fetch nsis-src.tar.bz2 "https://downloads.sourceforge.net/project/nsis/NSIS%203/$nsis/nsis-$nsis-src.tar.bz2" \
  a8ffe024602d46b6d766f9e1ce30c324ad2a24daeacd3efc2642d436a0c157ac
fetch nsis.zip "https://downloads.sourceforge.net/project/nsis/NSIS%203/$nsis/nsis-$nsis.zip" \
  ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8
fetch cable.zip https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip \
  bc44e8974191a5a2427d6c979e2dab08dbb09925f3f435dfa2f0ba3e45b6eb90

rm -rf cable nsis
unzip -q cable.zip -d cable
unzip -q nsis.zip
mv "nsis-$nsis" nsis
if [ ! -x makensis ]; then
  tar xjf nsis-src.tar.bz2
  scons -s -C "nsis-$nsis-src" -j "$(nproc)" makensis VERSION="$nsis" \
    SKIPSTUBS=all SKIPPLUGINS=all SKIPUTILS=all SKIPMISC=all >&2
  mv "nsis-$nsis-src/build/urelease/makensis/makensis" makensis
  rm -rf "nsis-$nsis-src"
fi
