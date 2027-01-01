#!/bin/sh
# Usage: install-cargo-c.sh folder
#
# Puts cargo-c in the folder, for the release workflow. It builds the C library.
#
# This is always the same version. The newest one can be a few hours old, and then nobody
# has tried it, and it can be without files to download. For another version, change the
# version and the checksums. The files are on
# https://github.com/lu-zero/cargo-c/releases
set -e
version=0.10.28

case "$(uname -s) $(uname -m)" in
    "Linux x86_64")
        name=cargo-c-x86_64-unknown-linux-musl.tar.gz
        checksum=debde8114216946e3f48cd8ec0c92e79734ec728baacd73e99d2889b56f18b3b
        ;;
    "Linux aarch64")
        name=cargo-c-aarch64-unknown-linux-musl.tar.gz
        checksum=8a04c74e5e430a8d508142cdbe6174583b9f268f16904484484d75bbffcb01c0
        ;;
    "Darwin arm64")
        name=cargo-c-macos.zip
        checksum=6fe6bafcf55d357eed1afa7c2114a793d264993898f60d46e4bef4558b2b2ed4
        ;;
    *)
        # There is no file for a Mac with an Intel processor. This takes some minutes.
        cargo install cargo-c --locked --version "$version" --root "$RUNNER_TEMP/cargo-c"
        mkdir -p "$1"
        cp "$RUNNER_TEMP"/cargo-c/bin/* "$1/"
        exit
        ;;
esac

mkdir -p "$1"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl --fail --silent --show-error --location --output "$work/$name" \
    "https://github.com/lu-zero/cargo-c/releases/download/v$version/$name"

# The Linux image can be without shasum. macOS has both, but its sha256sum is another
# program than the one on Linux, and does not know --check.
if command -v shasum > /dev/null; then
    echo "$checksum  $work/$name" | shasum -a 256 --check
else
    echo "$checksum  $work/$name" | sha256sum --check
fi

case "$name" in
    *.zip) unzip -q -o "$work/$name" -d "$1" ;;
    *) tar -xzf "$work/$name" -C "$1" ;;
esac
