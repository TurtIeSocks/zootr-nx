#!/usr/bin/env python3
"""Fails when a file of the library names a module of a layer above its own.

The library is splitting into crates. `.github/layers.toml` lists the
layers, the lowest first, and each one's modules. Until a layer's modules
move to a crate of their own, the compiler lets any file name any module,
and the move can't happen while a file below the line names one above it.
This holds the line: a crossing use is either on the file's `[up]` list or
fails the check, and a listed use that is gone fails it too, so the list
only shrinks.

  .github/scripts/layers.py          check the tree
  .github/scripts/layers.py --list   print the `[up]` table the tree has today

A use is `crate::NAME`, each first name of a `crate::{...}` group, and a
`super::` path that climbs to the crate's root, in a file's code. Comments,
string literals and tests don't count. Tests are a `tests.rs`, a file under
a `tests` folder and an item under `#[cfg(test)]`: a test that names a
layer above moves up with that layer.

`python3 -m doctest .github/scripts/layers.py` runs the examples below.
"""
import argparse
import os
import re
import sys

try:
    import tomllib
except ImportError:
    sys.exit("layers.py needs Python 3.11 or newer")

LISTED = ".github/layers.toml"
# What isn't code: a comment, a string (raw or not), a char. A lifetime
# (`'a`) has no closing quote, so it stays.
NOT_CODE = re.compile(
    r'''//[^\n]*|/\*.*?\*/|r(#*)".*?"\1|"(?:\\.|[^"\\])*"|'(?:\\[^']+|[^'\\\n])\'''', re.S)
USE = re.compile(r"(?<![\w:])(?:crate::|((?:super::)+))(\{|[a-z_][a-z0-9_]*)")
FIRST = re.compile(r"[a-z_][a-z0-9_]*")
TEST = re.compile(r"^[ \t]*#\[cfg\(test\)\][ \t]*$", re.M)
# What can follow `#[cfg(test)]` and ends at a `;` or its block, never at a comma.
ITEM = re.compile(r"(?:pub|fn|mod|use|const|static|struct|enum|union|impl|type|trait|unsafe|async|extern"
                  r"|let|if|for|while|match)\b|macro_rules!")


def blank(text):
    """`text` with what isn't code blanked out, each line where it was.

    >>> blank('a("crate::live"); // crate::nav\\nb')
    'a(); \\nb'
    >>> blank("let c = '{'; fn f<'a>(x: &'a str) {}")
    "let c = ; fn f<'a>(x: &'a str) {}"
    """
    return NOT_CODE.sub(lambda m: "\n" * m.group(0).count("\n"), text)


def item_end(text, at):
    """Where the item that starts at or after `text[at]` ends: the index after its last line.

    >>> src = "#[derive(Debug)]\\nfn a() {\\n    b();\\n}\\nfn c() {}\\n"
    >>> src[item_end(src, 0):]
    'fn c() {}\\n'
    >>> src = "let x = if a {\\n    1\\n} else {\\n    2\\n};\\nrest\\n"
    >>> src[item_end(src, 0):]
    'rest\\n'
    >>> src = "    field: crate::live::Memory,\\n    other: u8,\\n"
    >>> src[item_end(src, 0):]
    '    other: u8,\\n'
    >>> src = "fn a<T>(x: T)\\nwhere\\n    T: Clone,\\n{\\n}\\nrest\\n"
    >>> src[item_end(src, 0):]
    'rest\\n'
    """
    while True:  # its attributes first
        start = at + len(text[at:]) - len(text[at:].lstrip())
        if not text.startswith("#[", start):
            break
        at = text.find("\n", start) + 1 or len(text)
    by_comma = not ITEM.match(text, start)
    depth = 0
    for i in range(start, len(text)):
        ch = text[i]
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
            line_end = text.find("\n", i) + 1 or len(text)
            # A block's end ends the item, unless the line goes on (`} else {`).
            if depth == 0 and ch == "}" and not text[i + 1:line_end].strip(" \t\n;,)"):
                return line_end
            if depth < 0:  # the enclosing block closed: a last field or arm without a comma
                return text.rfind("\n", 0, i) + 1
        elif depth == 0 and (ch == ";" or (ch == "," and by_comma)):
            return text.find("\n", i) + 1 or len(text)
    return len(text)


def code(path, text):
    """`text` with comments, literals and tests blanked out. Nothing of a test file.

    >>> src = "use crate::x;\\n#[cfg(test)]\\nmod tests {\\n    use crate::live;\\n}\\nuse crate::y;\\n"
    >>> code("a/b.rs", src).split()
    ['use', 'crate::x;', 'use', 'crate::y;']
    >>> code("a/tests.rs", "use crate::live;")
    ''
    """
    parts = path.replace(os.sep, "/").split("/")
    if parts[-1] == "tests.rs" or "tests" in parts[:-1]:
        return ""
    text = blank(text)
    while True:
        test = TEST.search(text)
        if not test:
            return text
        end = item_end(text, test.end() + 1)
        text = text[:test.start()] + "\n" * text.count("\n", test.start(), end) + text[end:]


def group(text, at):
    """The first name of each item in the `{...}` group that opens at `text[at]`.

    >>> group("{live::{Memory, hash}, names, self}", 0)
    ['live', 'names', 'self']
    """
    depth, item, names = 0, "", []
    for ch in text[at:]:
        if ch == "{":
            depth += 1
            if depth == 1:
                continue
        elif ch == "}":
            depth -= 1
            if depth == 0:
                break
        if depth == 1 and ch == ",":
            names.append(item)
            item = ""
        elif depth >= 1:
            item += ch
    names.append(item)
    return [m.group(0) for m in (FIRST.search(n.strip()) for n in names) if m]


def named(path, text):
    """The crate's root names a file's code uses: (line, name) pairs.

    `path` is the file's, from the source folder: it says how many
    `super::` reach the root.

    >>> named("silver.rs", "use crate::sweep::spot;\\nuse super::{nav::graph, names};\\n")
    [(1, 'sweep'), (2, 'nav'), (2, 'names')]
    >>> named("shops/cursors.rs", "let d = super::super::nav::graph::dist(a, b);\\nsuper::nav::x();\\n")
    [(1, 'nav')]
    """
    parts = path.replace(os.sep, "/").removesuffix(".rs").split("/")
    depth = len(parts) - (parts[-1] == "mod") if parts != ["lib"] else 0
    found = []
    for hit in USE.finditer(text):
        climbs, name = hit.groups()
        if climbs and climbs.count("super::") != depth:
            continue
        line = text.count("\n", 0, hit.start()) + 1
        names = group(text, hit.end() - 1) if name == "{" else [name]
        found += [(line, n) for n in names]
    return found


def crossings(src, layers, modules):
    """Every use of a layer above the file's own: {file: {module: first line}}.

    `modules` are the source folder's top-level modules: a root name that
    isn't one (a macro, a re-export) is in no layer.
    """
    rest = next(i for i, layer in enumerate(layers) if layer["modules"] == "*")
    rank = dict.fromkeys(modules, rest)
    rank.update((m, i) for i, layer in enumerate(layers) if i != rest for m in layer["modules"])
    found = {}
    for root, _, files in os.walk(src):
        for f in sorted(files):
            if not f.endswith(".rs"):
                continue
            path = os.path.relpath(os.path.join(root, f), src).replace(os.sep, "/")
            own = rank.get(top(path), rest)
            text = code(path, open(os.path.join(root, f), encoding="utf-8").read())
            for line, name in named(path, text):
                if rank.get(name, -1) > own:
                    found.setdefault(path, {}).setdefault(name, line)
    return found


def top(path):
    """The top-level module a file, from the source folder, belongs to."""
    return path.split("/")[0].removesuffix(".rs")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--list", action="store_true", help="print the [up] table the tree has today")
    args = ap.parse_args()
    with open(LISTED, "rb") as f:
        listed = tomllib.load(f)
    src, layers = listed["src"], listed["layer"]
    modules = {top(e) for e in os.listdir(src) if e != "lib.rs"}
    rest = next(layer["name"] for layer in layers if layer["modules"] == "*")
    home = dict.fromkeys(modules, rest)
    for layer in layers:
        for m in layer["modules"] if layer["name"] != rest else []:
            if m not in modules:
                sys.exit(f"{LISTED}: {layer['name']} lists `{m}`, which is no module of {src}")
            if home[m] != rest:
                sys.exit(f"{LISTED}: `{m}` is in {home[m]} and in {layer['name']}")
            home[m] = layer["name"]
    found = crossings(src, layers, modules)
    if args.list:
        print("[up]")
        for path in sorted(found):
            print(f'"{path}" = [' + ", ".join(f'"{m}"' for m in sorted(found[path])) + "]")
        return
    allowed = listed.get("up", {})
    new = [(path, line, m) for path, uses in sorted(found.items()) for m, line in sorted(uses.items())
           if m not in allowed.get(path, [])]
    gone = [(path, m) for path, uses in sorted(allowed.items()) for m in uses
            if m not in found.get(path, {})]
    for path, line, m in new:
        print(f"{src}/{path}:{line}: names `{m}` ({home[m]}), a layer above its own ({home[top(path)]})")
    for path, m in gone:
        print(f"{LISTED}: {src}/{path} no longer names `{m}`: take it off the [up] list")
    if new:
        print(f"\nA file may name its own layer's modules and the ones below ({LISTED} lists them)."
              "\nMove what it uses down a layer, or the code that uses it up.")
    if new or gone:
        sys.exit(1)
    pairs = sum(len(v) for v in allowed.values())
    print(f"{len(layers)} layers, {pairs} listed uses of a layer above left to cut")


if __name__ == "__main__":
    main()
