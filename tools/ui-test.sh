#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q --offline -p thrust-editor
root=$(mktemp -d)
if command -v cygpath >/dev/null; then root=$(cygpath -m "$root"); fi
cleanup() {
    chmod -R u+w "$root"
    if [ -n "${KEEP:-}" ]; then echo "kept in $root"; else rm -rf "$root"; fi
}
trap cleanup EXIT
export THRUST_EDITOR_SILENT=1 GIT_CONFIG_GLOBAL=$root/gitconfig GIT_CONFIG_NOSYSTEM=1
printf '[user]\n\tname = Tester\n\temail = tester@example.com\n' >"$GIT_CONFIG_GLOBAL"
limited() {
    if command -v timeout >/dev/null; then
        timeout 400 "$@"
    else
        perl -e 'alarm 400; exec @ARGV' "$@"
    fi
}
export -f limited
one() {
    local name place
    name=$(basename "$1" .json)
    place=$root/$name
    mkdir -p "$place/home"
    sed "s|@ROOT@|$place|g" "$1" >"$place/steps.json"
    if THRUST_EDITOR_HOME=$place/home limited bash ../ThrustEngine/tools/gpu.sh share --limit 400 \
        ./target/debug/thrust-editor --drive "$place/steps.json" >"$place/log" 2>&1; then
        echo "ok      $name"
    else
        echo "failed  $name"
        grep -v '^ *[0-9.]* s ' "$place/log" | tail -3 | cut -c1-600
        return 1
    fi
}
export -f one
export root
ready() {
    local place=$root/ready
    mkdir -p "$place/home"
    printf '[{"new":{"folder":"%s","name":"Ready","template":"blocks"}},{"wait":{"at":"/pictures","above":0},"seconds":50}]' \
        "$place" >"$place/steps.json"
    for _ in 1 2 3 4; do
        THRUST_EDITOR_HOME=$place/home limited bash ../ThrustEngine/tools/gpu.sh share --limit 400 \
            ./target/debug/thrust-editor --drive "$place/steps.json" >"$place/log" 2>&1 && return
        rm -rf "$place/Ready"
    done
    echo "the game process does not start, see the first scenario"
}
ready
if [ $# -eq 0 ]; then set -- tests/drive/*.json; fi
printf '%s\n' "$@" | xargs -P "${JOBS:-3}" -I{} bash -c 'one "$1"' _ {}
