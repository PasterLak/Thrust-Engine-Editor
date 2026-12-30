#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
git -C ../ThrustEngine fetch -q origin
commit=$(git -C ../ThrustEngine rev-parse main)
if ! git -C ../ThrustEngine merge-base --is-ancestor "$commit" origin/main; then
    echo "push the engine first, $commit is not on GitHub" >&2
    exit 1
fi
echo "$commit" >engine.commit
echo "the editor now belongs to engine $commit"
