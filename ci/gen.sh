#!/bin/sh
set -eu
export LC_ALL=C
cd "$(dirname "$0")/.."

put() {
    if [ ! -f "$1" ] || ! printf '%s' "$2" | cmp -s - "$1"; then
        printf '%s' "$2" >"$1"
    fi
}

screens() {
    out=""
    for file in web/src/screens/*.ts; do
        [ -e "$file" ] || continue
        name=$(basename "$file" .ts)
        out="${out}export * as $name from \"./screens/$name.ts\";
"
    done
    put web/src/screens.ts "$out"
}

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

screens
lock
