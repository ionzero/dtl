#!/bin/sh
# Usage: package.sh folder
#
# Makes the archive for this platform that others can download, tests it, and
# puts it in the folder.
set -e
mkdir -p "$1"
out=$(cd "$1" && pwd)
cd "$(dirname "$0")"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name="dtl-$version-$(uname -s | tr '[:upper:]' '[:lower:]')-$(uname -m)"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

DESTDIR="$work" ./install.sh "/$name"
tests/installed.sh "$work/$name"
tar -czf "$out/$name.tar.gz" -C "$work" "$name"
echo "$out/$name.tar.gz"
