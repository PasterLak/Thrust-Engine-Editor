#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo clippy -q --offline -p thrust-stage --all-targets --features live -- -D warnings
rm -f ready/seal.json
cargo build -q --offline --release -p thrust-editor
built=${CARGO_TARGET_DIR:-target}/release
end=""
if [ -f "$built/thrust-editor.exe" ]; then end=.exe; fi
mkdir -p ready
"$built/thrust-editor$end" --seal
mv ready/seal.json ready/seal.next
cargo build -q --offline --release -p thrust-stage --features live --bin thrust-ready-stage
cargo build -q --offline --release -p thrust-stage --features loose,upscaled --bin thrust-ready-game
for program in stage game; do
    cp "$built/thrust-ready-$program$end" "ready/thrust-ready-$program$end"
done
mv ready/seal.next ready/seal.json
echo "$built/thrust-editor$end"
