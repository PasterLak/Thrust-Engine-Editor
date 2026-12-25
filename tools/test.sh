#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test -q --offline --workspace "$@"
cargo test -q --offline -p thrust-stage --features live
