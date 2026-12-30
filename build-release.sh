#!/bin/sh
# Usage: build-release.sh folder
#
# Builds what a release has for the platform this runs on, and puts it in the
# folder: an archive with the C library, and one with the dtl and dtlr commands and
# their manual pages.
set -e
mkdir -p "$1"
out=$(cd "$1" && pwd)
cd "$(dirname "$0")"

crates/dtl-c/package.sh "$out"

version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/dtl-cli/Cargo.toml | head -1)
system=$(uname -s | tr '[:upper:]' '[:lower:]')
name="dtl-tools-$version-$system-$(uname -m)"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cargo build --locked --release --package dtl-cli
# man looks in man/man1 next to a command, so the pages work if this folder is in PATH.
mkdir -p "$work/$name/man/man1"
cp target/release/dtl target/release/dtlr LICENSE "$work/$name/"
cp crates/dtl-cli/man/dtl.1 crates/dtl-cli/man/dtlr.1 "$work/$name/man/man1/"
python3 crates/dtl-c/notices.py dtl-cli > "$work/$name/THIRD-PARTY.txt"
strip "$work/$name/dtl" "$work/$name/dtlr"
# A last check that they start, and give the right answer.
answer=$(echo '{"a": 2}' | "$work/$name/dtl" -I json -e '$a * 21')
[ "$answer" = 42 ] || { echo "dtl gives '$answer', and not 42" >&2 && exit 1; }
tar -czf "$out/$name.tar.gz" -C "$work" "$name"
echo "$out/$name.tar.gz"
