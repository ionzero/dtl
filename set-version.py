#!/usr/bin/env python3
"""Changes the version of all packages, which are released together.

Usage: ./set-version.py 7.0.0-rc2 [folder...]

This changes the repository that it is in, and the dtl-js and dtl-py folders that you
name. dtl-go gets its version from the C library, so it does not need this.
"""

import re
import sys
from pathlib import Path

# A line with the version of a package itself, or with that of a dtl package it uses.
# The versions of all other packages stay as they are.
OWN_VERSION = re.compile(r'^(version = )".*"', re.MULTILINE)
DTL_DEPENDENCY = re.compile(r'^(dtl.*\bversion = )"[^"]*"', re.MULTILINE)
LOCKED = re.compile(r'^(name = "dtl-.*"\nversion = )".*"', re.MULTILINE)
# The first ones in a file of npm are those of the package itself.
NPM_VERSION = re.compile(r'("name": "dtl-js",\n\s*"version": )".*"')


def change(file: Path, version: str, *patterns: re.Pattern) -> None:
    text = file.read_text()
    changed = text
    for pattern in patterns:
        changed, count = pattern.subn(rf'\g<1>"{version}"', changed)
        if count == 0 and pattern is not DTL_DEPENDENCY:
            sys.exit(f"{file} has no version to change")
    if changed != text:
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
    # The release workflows only build versions such as 7.0.0 and 7.0.0-rc1.
    if len(sys.argv) < 2 or not re.fullmatch(r"\d+\.\d+\.\d+(-rc\d+)?", sys.argv[1]):
        sys.exit(__doc__)
    version = sys.argv[1]
    here = Path(__file__).resolve().parent
    for folder in [here, *map(Path, sys.argv[2:])]:
        for name in ("Cargo.toml", "core/Cargo.toml", "crates/*/Cargo.toml"):
            for manifest in sorted(folder.glob(name)):
                # The file for a workspace has no package in it.
                if "[package]" in manifest.read_text():
                    change(manifest, version, OWN_VERSION, DTL_DEPENDENCY)
        # Without this, cargo refuses to build with --locked.
        for name in ("Cargo.lock", "core/Cargo.lock"):
            if (folder / name).exists():
                change(folder / name, version, LOCKED)
        for name in ("package.json", "package-lock.json"):
            if (folder / name).exists():
                change(folder / name, version, NPM_VERSION)
    change_header(here / "crates/dtl-c/include/dtl.h", version)


main()
