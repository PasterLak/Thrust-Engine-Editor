#!/usr/bin/env bash
set -uo pipefail
log=$(mktemp)
"$@" 2>&1 | tee "$log"
code=${PIPESTATUS[0]}
if [ "$code" -ne 0 ]; then
    awk '/panicked at/ { place = $0; getline; print place " " $0; next } /^error|^Diff in|FAILED$/' "$log" \
        | sort -u | head -n 20 | cut -c1-2000 | sed 's/^/::error::/'
fi
exit "$code"
