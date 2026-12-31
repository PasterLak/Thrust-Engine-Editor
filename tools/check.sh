#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all --check
cargo clippy -q --offline --workspace --all-targets -- -D warnings
cargo clippy -q --offline -p thrust-stage --all-targets --features live,sharp -- -D warnings
cargo clippy -q --offline -p thrust-stage --all-targets --features vr -- -D warnings
cargo clippy -q --offline -p thrust-stage --all-targets --features loose -- -D warnings
cargo clippy -q --offline -p thrust-stage --all-targets --features loose,upscaled -- -D warnings
if cargo tree --offline -p thrust-stage --no-default-features --features loose,upscaled -e normal | grep -q "thrust-wire\|thrust-xr"; then
    echo "a shipped game would contain editor or headset code" >&2
    exit 1
fi
if grep -rn "THRUST_EDITOR" crates/thrust-play/src crates/thrust-stage/src/shipped.rs; then
    echo "editor settings leaked into game code" >&2
    exit 1
fi
echo "checks passed"
