"""Writes the licenses of everything that is inside the library. With the name of
another folder in crates, such as dtl-cli, it does so for the programs there.

Whoever passes on the library, or a program that contains it, has to pass these
on too.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).parent.parent / (sys.argv[1] if len(sys.argv) > 1 else "dtl-c")
# The first of these that a package has is used. They only differ in length.
FILES = ["LICENSE-MIT", "LICENSE", "LICENSE.txt", "NOTICE.md", "LICENSE-APACHE", "COPYING"]


def cargo(*args):
    return subprocess.run(["cargo", *args], cwd=HERE, check=True, capture_output=True, text=True).stdout


def inside():
    """The names and versions of the packages that end up in the library."""
    tree = cargo("tree", "-e", "normal,no-proc-macro", "--prefix", "none", "-f", "{p}")
    return {tuple(line.replace(" v", " ").split()[:2]) for line in tree.splitlines()}


def pcre2(folder):
    """PCRE2 has its license at the top of every source file."""
    text = (folder / "upstream/src/pcre2_match.c").read_text()
    return re.search(r"/\* (PCRE is a library.*?)\*/", text, re.S)[1]


def license_of(package):
    folder = Path(package["manifest_path"]).parent
    for name in FILES:
        if (folder / name).exists():
            return (folder / name).read_text()
    # It has no file, only the name of a license whose text is above or below.
    authors = ", ".join(package["authors"]) or package["repository"]
    return f"Copyright (c) {authors}\n\nUsed under the license {package['license']}."


def main():
    packages = json.loads(cargo("metadata", "--format-version", "1"))["packages"]
    wanted = inside()
    texts = {}
    for package in packages:
        name, version = package["name"], package["version"]
        if (name, version) not in wanted or package["source"] is None:
            continue
        texts.setdefault(license_of(package).strip(), []).append(f"{name} {version}")
        if name == "pcre2-sys":
            text = pcre2(Path(package["manifest_path"]).parent)
            texts.setdefault(text.strip(), []).append("PCRE2")
    rust = subprocess.run(["rustc", "--version"], check=True, capture_output=True, text=True).stdout
    print("This software contains the following software of others.\n")
    print(f"The Rust standard library, from {rust.strip()}, is under the MIT or Apache 2.0")
    print("license: https://github.com/rust-lang/rust/blob/main/COPYRIGHT")
    for text, names in sorted(texts.items(), key=lambda entry: entry[1]):
        print("\n" + "=" * 78 + "\n" + ", ".join(names) + "\n\n" + text)


main()
