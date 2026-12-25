#!/usr/bin/env bash
set -euo pipefail
script=$(realpath "$1")
cd "$(dirname "$0")/.."
home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT
export THRUST_EDITOR_HOME=$home THRUST_EDITOR_SILENT=1
cargo run -q --offline -p thrust-editor -- --drive "$script" "${@:2}"
