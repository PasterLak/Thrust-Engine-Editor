#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
for tree in . ../ThrustEngine; do
    if [ -n "$(git -C "$tree" status --porcelain)" ]; then
        echo "$tree has uncommitted changes, commit them before packing" >&2
        exit 1
    fi
done
place=$PWD/target/windows-package
triple=x86_64-pc-windows-gnu
folder=$place/pack/ThrustEditor
archive=$place/ThrustEditor-windows-x64.zip
remap="--remap-path-prefix=$HOME=home --remap-path-prefix=$(dirname "$PWD")=thrust"
library=$(dirname "$(x86_64-w64-mingw32-gcc -print-file-name=libstdc++.a)")
export RUSTFLAGS="$remap -C strip=symbols -L native=$library" CXXSTDLIB_STATIC=1 CARGO_TARGET_DIR=$place
cargo build -q --offline --release --target "$triple" -p thrust-editor
cargo build -q --offline --release --target "$triple" -p thrust-stage --features live --bin thrust-ready-stage
cargo build -q --offline --release --target "$triple" -p thrust-stage --features loose,upscaled --bin thrust-ready-game
for program in thrust-editor thrust-ready-stage thrust-ready-game; do
    if x86_64-w64-mingw32-objdump -p "$place/$triple/release/$program.exe" | grep -iE "DLL Name: lib"; then
        echo "$program.exe needs a library that Windows does not have" >&2
        exit 1
    fi
done
rm -rf "$place/pack"
mkdir -p "$folder/ThrustEditor" "$folder/ThrustEngine"
git archive HEAD -- . ":!docs/pictures" | tar x -C "$folder/ThrustEditor"
git -C ../ThrustEngine archive HEAD -- . ":!docs/media" | tar x -C "$folder/ThrustEngine"
cp "$place/$triple/release/thrust-editor.exe" "$folder/"
mkdir -p "$folder/ThrustEditor/ready"
cp "$place/$triple/release/"thrust-ready-{stage,game}.exe "$folder/ThrustEditor/ready/"
rm -f "$archive"
(cd "$place/pack" && zip -qr "$archive" ThrustEditor)
echo "$archive"
