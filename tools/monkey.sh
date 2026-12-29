#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
count=${1:-12}
first=${2:-$RANDOM}
command -v bwrap >/dev/null || { echo "monkey.sh needs bubblewrap, it keeps random clicks away from your files"; exit 2; }
cargo build -q --offline -p thrust-editor
root=$(mktemp -d)
export root editor=$PWD size=${SIZE:-1600x900}
one() {
    local place=$root/$1 code=0
    mkdir -p "$place/home"
    python3 tools/monkey.py "$1" "$2" "$place" "${STEPS:-250}" "$size" >"$place/steps.json"
    THRUST_EDITOR_HOME=$place/home THRUST_EDITOR_SILENT=1 RUST_BACKTRACE=1 timeout 58 \
        bash ../ThrustEngine/tools/gpu.sh share bwrap --ro-bind / / --dev-bind /dev /dev --proc /proc \
        --overlay-src "$editor/sdk" --tmp-overlay "$editor/sdk" --bind "$place" "$place" \
        --ro-bind /dev/null "/run/user/$(id -u)/bus" --unshare-net --unshare-pid --die-with-parent \
        ./target/debug/thrust-editor --drive "$place/steps.json" --size "$size" >"$place/log" 2>&1 || code=$?
    if [ "$code" = 0 ]; then
        echo "ok      $1 $2"
    else
        echo "failed  $1 $2 ($code)"
        grep -m1 -A2 'panicked\|^\[drive\]' "$place/log" | cut -c1-300
        return 1
    fi
}
export -f one
templates=(start blocks flat hero lua jumper castle detective museum valley isle meadow playground vr empty walk side)
status=0
for ((index = 0; index < count; index++)); do
    echo "$((first + index)) ${templates[index % ${#templates[@]}]}"
done | xargs -P "${JOBS:-4}" -L1 bash -c 'one "$0" "$1"' || status=1
echo "pictures of the last moment: $root/*/end.png"
exit "$status"
