#!/bin/sh
# Usage: [DESTDIR=staging] install.sh [prefix]
#
# Builds the C library and installs it, under /usr/local if there is no prefix.
# Needs Rust, a C compiler, Python and cargo-c (cargo install cargo-c).
#
#   include/dtl.h
#   lib/libdtl.so, libdtl.a, pkgconfig/dtl.pc and cmake/dtl/
#   share/doc/dtl/  the licenses and an example
set -e
prefix=${1:-/usr/local}
cd "$(dirname "$0")"
root="${DESTDIR:-}$prefix"

cargo cinstall --release --locked --prefix="$prefix" --libdir="$prefix/lib" \
    --destdir="${DESTDIR:-/}"
./hide.sh "$root/lib/libdtl.a"

if [ "$(uname)" = Linux ]; then
    strip --strip-unneeded "$(readlink -f "$root/lib/libdtl.so")"
elif [ "$(uname)" = Darwin ]; then
    # A program looks for the library under the name inside it. With @rpath that
    # is not one fixed folder. Changing it breaks the signature that macOS wants
    # on ARM, so the library is signed again ("-" is without an identity).
    library=$(ls "$root"/lib/libdtl.*.*.*.dylib)
    link=$(basename "$(otool -D "$library" | tail -1)")
    install_name_tool -id "@rpath/$link" "$library"
    codesign --force --sign - "$library"
fi

# Finds the files next to it, so that they can be moved together.
sed -i.bak 's|^prefix=.*|prefix=${pcfiledir}/../..|' "$root/lib/pkgconfig/dtl.pc"
rm "$root/lib/pkgconfig/dtl.pc.bak"

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
mkdir -p "$root/lib/cmake/dtl" "$root/share/doc/dtl"
cp cmake/dtl-config.cmake "$root/lib/cmake/dtl/"
sed "s/@VERSION@/$version/" cmake/dtl-config-version.cmake \
    > "$root/lib/cmake/dtl/dtl-config-version.cmake"
cp README.md example.c ../../LICENSE "$root/share/doc/dtl/"
python3 notices.py > "$root/share/doc/dtl/THIRD-PARTY.txt"
