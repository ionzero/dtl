#!/bin/sh
# Usage: check-version.sh v7.0.0
#
# Checks that every package has this version. They are released together, and one
# that was forgotten could not be corrected after it is published.
set -e
cd "$(dirname "$0")"
wanted=${1#v}
wrong=0

for manifest in crates/*/Cargo.toml; do
    # The first line that starts with "version" is the one of the package itself.
    found=$(sed -n 's/^version = "\(.*\)"/\1/p' "$manifest" | head -1)
    if [ "$found" != "$wanted" ]; then
        echo "$manifest has version $found, and not $wanted" >&2
        wrong=1
    fi
done
exit $wrong
