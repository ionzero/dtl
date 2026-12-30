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

# rust_eh_personality is what Rust runs when a panic goes through a function. On macOS it
# cannot be local: the linker then looks for a global one, and finds none, or takes that
# of another library. So it stays global, and gets a name that is only ours.
#
# macOS has no command that renames a symbol. The new name is as long as the old one, so
# that it can replace it in the file, where each name is between two zero bytes.
hide_on_macos() {
    { cat "$work/names" && echo _rust_eh_personality; } > "$work/kept"
    # -S leaves out the debug information. The strip command would link again, and make
    # the same mistake with local functions.
    "${CC:-cc}" -r -nostdlib -Wl,-all_load -Wl,-S -Wl,-exported_symbols_list,"$work/kept" \
        -o "$work/dtl.o" "$library"
    python3 - "$work/dtl.o" << 'END'
import sys
from pathlib import Path

file = Path(sys.argv[1])
content = file.read_bytes()
old = b"\0_rust_eh_personality\0"
new = b"\0_rust_eh_persona_dtl\0"
if content.count(old) != 1:
    sys.exit(f"hide.sh: expected _rust_eh_personality once, and not {content.count(old)} times")
file.write_bytes(content.replace(old, new))
END
}

case "$(uname)" in
    Linux) hide_on_linux ;;
    Darwin) hide_on_macos ;;
    *) echo "hide.sh: does not know how to do this on $(uname)" >&2 && exit 1 ;;
esac

rm "$library"
"${AR:-ar}" rcs "$library" "$work/dtl.o"
