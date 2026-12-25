#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo clippy -q --offline -p thrust-stage --all-targets --features live -- -D warnings
cargo build -q --offline --release -p thrust-editor
CARGO_NET_OFFLINE=true ./target/release/thrust-editor --prepare | tail -n 1
echo "target/release/thrust-editor"
