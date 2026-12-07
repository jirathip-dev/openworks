#!/bin/sh
set -eu
export LC_ALL=C
cd "$(dirname "$0")/.."

lock() {
    if [ -n "$(git ls-files --unmerged -- Cargo.lock)" ]; then
        git rev-parse --verify --quiet MERGE_HEAD >/dev/null || {
            echo "ci/gen.sh: Cargo.lock is conflicted outside a merge: take either side, then run this again" >&2
            exit 1
        }
        git show MERGE_HEAD:Cargo.lock >Cargo.lock
    fi
    cargo update --workspace --quiet
}

lock
