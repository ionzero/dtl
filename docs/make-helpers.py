#!/usr/bin/env python3
"""Makes docs/helpers.md from the documentation of the helpers. Use it after a change there:

    cargo build --bin dtl && python3 docs/make-helpers.py

With --check it changes nothing, and fails if the page is not up to date.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PAGE = ROOT / "docs/helpers.md"
DTL = ROOT / "target/debug/dtl"

INTRODUCTION = """# Helpers

This page shows all the helpers of DTL. `dtlr` shows the same information: type `.help` and
the name of a helper.

In the syntax of a helper, square brackets show an argument that is not always necessary. The
brackets are not part of the expression.

A program can add its own helpers. Refer to the documentation of your DTL package.

`docs/make-helpers.py` makes this page. Do not change it here.
"""


def read_groups():
    """The groups of dtlr's help, as (title, names)."""
    source = (ROOT / "crates/dtl-cli/src/repl/topics.rs").read_text()
    table = source[source.index("pub const GROUPS") :]
    return [(title, names.split()) for title, names in re.findall(r'\("([^"]+)", "([^"]+)"\)', table)]


# These depend on the time or on chance.
VARIES = re.compile(r"\b(now|rand|random|random_\w+)\(|\buuid\(\)|tz_offset\('[^']*'\)$")


def evaluate(expression):
    """The result as JSON text, or None if it is not the same every time."""
    if VARIES.search(expression):
        return None
    command = [DTL, "-c", "-I", "json", "-e", expression]
    result = subprocess.run(command, input="{}", capture_output=True, text=True, check=True)
    return result.stdout.strip()


def code(text):
    """Text as code in a table, where a | would end the cell."""
    marks = "``" if "`" in text else "`"
    space = " " if "`" in text else ""
    return f"{marks}{space}{text.replace('|', chr(92) + '|')}{space}{marks}"


def describe(name, helper):
    lines = [f"### {name}", "", f"```\n{helper['syntax']}\n```", "", helper["description"], ""]
    lines += [f"**Result:** {helper['returns']}", ""]
    examples = helper.get("examples", [])
    if examples:
        lines += ["| Example | Result |", "| --- | --- |"]
        for example in examples:
            result = evaluate(example)
            shown = "Different each time" if result is None else code(result)
            lines.append(f"| {code(example)} | {shown} |")
        lines.append("")
    return "\n".join(lines)


def table_of(names, helpers):
    """One table for many small helpers."""
    lines = ["| Helper | Function |", "| --- | --- |"]
    lines += [f"| {code(helpers[name]['syntax'])} | {helpers[name]['description']} |" for name in names]
    return "\n".join(lines) + "\n"


def make_page():
    helpers = json.loads((ROOT / "crates/dtl/src/helper/docs.json").read_text())
    groups = read_groups()
    grouped = {name for _, names in groups for name in names}
    rest = [name for name in helpers if name not in grouped]
    groups.append(("Other", [name for name in rest if not name.startswith("math.")]))
    parts = [INTRODUCTION]
    for title, names in groups:
        parts += [f"## {title}\n"] if names else []
        parts += [describe(name, helpers[name]) for name in names if name in helpers]
    parts += ["## Math\n", table_of([name for name in rest if name.startswith("math.")], helpers)]
    return "\n".join(parts)


page = make_page()
if "--check" not in sys.argv:
    PAGE.write_text(page)
elif PAGE.read_text() != page:
    sys.exit("docs/helpers.md is not up to date: use docs/make-helpers.py")
