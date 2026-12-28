#!/bin/sh
# Usage: build-release.sh folder
#
# Builds what a release has for the platform this runs on, and puts it in the
# folder: an archive with the C library, and one with the dtl and dtlr commands.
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
mkdir "$work/$name"
cp target/release/dtl target/release/dtlr LICENSE "$work/$name/"
strip "$work/$name/dtl" "$work/$name/dtlr"
# A last check that they start, and give the right answer.
answer=$(echo '{"a": 2}' | "$work/$name/dtl" -I json -e '$a * 21')
[ "$answer" = 42 ] || { echo "dtl gives '$answer', and not 42" >&2 && exit 1; }
tar -czf "$out/$name.tar.gz" -C "$work" "$name"
echo "$out/$name.tar.gz"
