#!/bin/sh
# Usage: ./test-languages.sh
#
# Tests the packages for other languages with the DTL in this folder, to see before a
# release what they will have to change. Nothing here depends on the result: those
# packages use a published DTL, and move to a new one when they are ready for it.
#
# They are expected next to this repository, and one that is not there is left out. This
# uses a copy of what is committed there, and changes nothing. Python needs a virtual
# environment with maturin and pytest, and JavaScript needs WASI_SDK; see
# dtl-js/build.sh.
set -e
core=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Usage: copy repository
copy() {
    [ -d "$core/../$1" ] || return 1
    echo "== $1 =="
    git clone --quiet "$core/../$1" "$work/$1"
    cd "$work/$1"
}

if copy dtl-go; then
    "$core/crates/dtl-c/package.sh" "$work/archives"
    ./update.sh "$core" "$work"/archives/*.tar.gz
    go vet .
    go test .
fi
if copy dtl-py; then
    ./develop.sh "$core"
    python -m pytest -q
fi
if copy dtl-js; then
    npm ci
    ./build.sh "$core"
    npm test
fi
