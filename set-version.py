#!/usr/bin/env python3
"""Changes the version of all packages in this repository, which are released together.

Usage: ./set-version.py 7.0.0-rc2
"""

import re
import sys
from pathlib import Path

# The version of a package itself, and that of a package of ours that it uses. The
# versions of all other packages stay as they are.
OWN_VERSION = re.compile(r'^(version = ").*(")', re.MULTILINE)
DTL_DEPENDENCY = re.compile(r'^(dtl.*\bversion = "=)[^"]*(")', re.MULTILINE)
LOCKED = re.compile(r'^(name = "dtl-.*"\nversion = ").*(")', re.MULTILINE)


def change(file: Path, version: str, *patterns: re.Pattern) -> None:
    text = file.read_text()
    changed = text
    for pattern in patterns:
        changed = pattern.sub(rf"\g<1>{version}\g<2>", changed)
    file.write_text(changed)
    print(file)


def change_header(file: Path, version: str) -> None:
    """The header of the C library also has the three numbers."""
    major, minor, patch = version.split("-")[0].split(".")
    values = {"_MAJOR": major, "_MINOR": minor, "_PATCH": patch, "": f'"{version}"'}
    text = file.read_text()
    for name, value in values.items():
        text = re.sub(rf"(#define DTL_VERSION{name}) .*", rf"\g<1> {value}", text)
    file.write_text(text)
    print(file)


def main() -> None:
    # The release workflow only builds versions such as 7.0.0 and 7.0.0-rc1.
    if len(sys.argv) != 2 or not re.fullmatch(r"\d+\.\d+\.\d+(-rc\d+)?", sys.argv[1]):
        sys.exit(__doc__)
    version = sys.argv[1]
    here = Path(__file__).resolve().parent
    for manifest in sorted(here.glob("crates/*/Cargo.toml")):
        change(manifest, version, OWN_VERSION, DTL_DEPENDENCY)
    # Without this, cargo refuses to build with --locked.
    change(here / "Cargo.lock", version, LOCKED)
    change_header(here / "crates/dtl-c/include/dtl.h", version)


main()
