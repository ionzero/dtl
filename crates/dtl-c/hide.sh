#!/bin/sh
# Usage: hide.sh library.a
#
# Hides everything in the static library that is not in dtl.h. It contains PCRE2
# and the Rust library, whose functions would otherwise clash with those of a
# program that has its own.
#
# This joins the library into one object file, so that the functions can find each
# other, and then makes all but ours local to that file.
set -e
library=$1
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The test the_header_is_complete checks that these are the functions in dtl.h.
# macOS puts an underscore before every name.
nm "$library" 2>/dev/null | awk '$2 == "T" && $3 ~ /^_?dtl_/ {print $3}' |
    sort -u > "$work/names"

hide_on_linux() {
    # Naming our functions as wanted lets the linker drop what they never use.
    sed 's/^/--undefined=/' "$work/names" > "$work/wanted"
    "${LD:-ld}" -r --gc-sections "@$work/wanted" -o "$work/dtl.o" "$library"
    "${OBJCOPY:-objcopy}" --strip-debug --keep-global-symbols="$work/names" "$work/dtl.o"
}

hide_on_macos() {
    "${CC:-cc}" -r -nostdlib -Wl,-all_load -Wl,-exported_symbols_list,"$work/names" \
        -o "$work/dtl.o" "$library"
    strip -S "$work/dtl.o"
}

case "$(uname)" in
    Linux) hide_on_linux ;;
    Darwin) hide_on_macos ;;
    *) echo "hide.sh: does not know how to do this on $(uname)" >&2 && exit 1 ;;
esac

rm "$library"
"${AR:-ar}" rcs "$library" "$work/dtl.o"
