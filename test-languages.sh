#!/bin/sh
# Tests the packages for other languages with the DTL in this repository. They are
# expected next to it, and one that is not there is left out.
set -e
core=$(cd "$(dirname "$0")" && pwd)

if [ -d "$core/../dtl-go" ]; then
    archives=$(mktemp -d)
    "$core/crates/dtl-c/package.sh" "$archives"
    (cd "$core/../dtl-go" && ./update.sh "$core" "$archives"/*.tar.gz && go vet . && go test .)
fi
if [ -d "$core/../dtl-py" ]; then
    (cd "$core/../dtl-py" && ./develop.sh "$core" && python -m pytest -q)
fi
# This one also needs WASI_SDK; see dtl-js/build.sh.
if [ -d "$core/../dtl-js" ]; then
    (cd "$core/../dtl-js" && npm ci && ./build.sh "$core" && npm test)
fi
