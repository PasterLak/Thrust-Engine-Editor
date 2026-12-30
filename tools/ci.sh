#!/usr/bin/env bash
set -uo pipefail
log=$(mktemp)
"$@" 2>&1 | tee "$log"
code=${PIPESTATUS[0]}
if [ "$code" -ne 0 ]; then
    grep -E "^error|panicked at|^Diff in|FAILED$" "$log" | sort -u | head -n 20 | cut -c1-300 | sed 's/^/::error::/'
fi
exit "$code"
