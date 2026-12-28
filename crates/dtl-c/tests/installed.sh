#!/bin/sh
# Usage: installed.sh prefix
#
# Uses an installed library as somebody else's project would: with pkg-config and
# with CMake, shared and static, and next to another PCRE2.
set -e
prefix=$(cd "$1" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export PKG_CONFIG_PATH="$prefix/lib/pkgconfig"
cc=${CC:-cc}
example="$prefix/share/doc/dtl/example.c"

# Usage: expect label program
#
# The library paths are only for the program. They cannot be given to it through
# env, because macOS removes DYLD_* from what its own commands start.
expect() {
    label=$1
    answer=$(LD_LIBRARY_PATH="$prefix/lib" DYLD_LIBRARY_PATH="$prefix/lib" "$2")
    if [ "$answer" != 10 ]; then echo "$label gives '$answer'" >&2 && exit 1; fi
    echo "$label works"
}

# The flags are lists of words, so they have no quotes.
$cc "$example" $(pkg-config --cflags --libs dtl) -o "$work/shared"
expect "pkg-config, shared" "$work/shared"

private=$(pkg-config --libs --static dtl | sed 's/-L[^ ]*//; s/-ldtl//')
$cc "$example" $(pkg-config --cflags dtl) "$prefix/lib/libdtl.a" $private -o "$work/static"
expect "pkg-config, static" "$work/static"

$cc "$example" "$here/clash.c" $(pkg-config --cflags dtl) "$prefix/lib/libdtl.a" $private \
    -o "$work/clash"
expect "a program with its own PCRE2" "$work/clash"

if command -v cmake > /dev/null; then
    cp -R "$here/cmake" "$work/project"
    cp "$example" "$work/project/example.c"
    cmake -S "$work/project" -B "$work/build" -DCMAKE_PREFIX_PATH="$prefix" > "$work/log" ||
        { cat "$work/log" && exit 1; }
    cmake --build "$work/build" > "$work/log" || { cat "$work/log" && exit 1; }
    expect "CMake, shared" "$work/build/shared"
    expect "CMake, static" "$work/build/static"
fi
