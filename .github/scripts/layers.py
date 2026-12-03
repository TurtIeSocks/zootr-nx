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

A use is a `crate::` or `super::` path in a file's code, each path of a
`{...}` group counted. Comments, string literals and tests don't count.
Tests are a `tests.rs`, a file under a `tests` folder and an item under
`#[cfg(test)]`: a test that names a layer above moves up with that layer.

A module that splits keeps its lower half's folder until the move: a layer's
`files` lists the files of a module below that belong to it, and a path that
names one (`crate::map::sketch`, or `super::sketch` beside it) names that
layer.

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
NAME = re.compile(r"[a-z_][a-z0-9_]*")
SPACE = re.compile(r"\s*")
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


def tree(text, at, base=""):
    """The paths the use tree at `text[at]` names under `base`, and where it ends.

    A path is its lowercase names: it stops at a type, a `*` or a `self`.

    >>> tree("map::{art::Area, sketch::{self, bake}, pins}; rest", 0)[0]
    ['map::art', 'map::sketch', 'map::sketch::bake', 'map::pins']
    >>> tree("{live::{Memory, hash}, names, self}", 0)[0]
    ['live', 'live::hash', 'names']
    >>> tree("graph::dist(a, b)", 0, "nav")
    (['nav::graph::dist'], 11)
    """
    names = [base] if base else []
    while True:
        at = SPACE.match(text, at).end()
        if text.startswith("{", at):
            found, at = [], at + 1
            while at < len(text) and text[at] != "}":
                paths, at = tree(text, at, "::".join(names))
                found += paths
                depth = 0  # the rest of the item (`Area as A`), to its comma or the group's end
                while at < len(text) and (depth or text[at] not in ",}"):
                    depth += (text[at] == "{") - (text[at] == "}")
                    at += 1
                at = SPACE.match(text, at + text.startswith(",", at)).end()
            return found, at + 1
        name = NAME.match(text, at)
        if not name or name.group(0) == "self":
            break
        names.append(name.group(0))
        at = name.end()
        if not text.startswith("::", at):
            break
        at += 2
    return ["::".join(names)] if names else [], at


def module(path):
    """A file's module path, from the source folder.

    >>> module("map/sketch.rs"), module("nav/mod.rs"), module("lib.rs")
    ('map::sketch', 'nav', '')
    """
    parts = path.replace(os.sep, "/").removesuffix(".rs").split("/")
    return "::".join(parts[:-1] if parts[-1] in ("mod", "lib") else parts)


def named(path, text):
    """The paths a file's code names, each from the crate's root: (line, path) pairs.

    `path` is the file's, from the source folder: it says where a `super::`
    climbs to.

    >>> named("silver.rs", "use crate::sweep::spot;\\nuse super::{nav::graph, names};\\n")
    [(1, 'sweep::spot'), (2, 'nav::graph'), (2, 'names')]
    >>> named("shops/cursors.rs", "let d = super::super::nav::graph::dist(a, b);\\nsuper::nav::x();\\n")
    [(1, 'nav::graph::dist'), (2, 'shops::nav::x')]
    >>> named("map/art.rs", "super::sketch::bake(romfs, game, &dir)?;")
    [(1, 'map::sketch::bake')]
    """
    here = [n for n in module(path).split("::") if n]
    found = []
    for hit in USE.finditer(text):
        climbs = (hit.group(1) or "").count("super::")
        if climbs > len(here):
            continue
        base = "::".join(here[:len(here) - climbs]) if climbs else ""
        line = text.count("\n", 0, hit.start()) + 1
        found += [(line, p) for p in tree(text, hit.start(2), base)[0]]
    return found


def owner(path, rank):
    """What the module path `path` belongs to: its longest start that has a layer.

    >>> rank = {"map": 0, "map::sketch": 1}
    >>> owner("map::sketch::bake", rank), owner("map::art", rank), owner("needs_names", rank)
    ('map::sketch', 'map', None)
    """
    names = path.split("::")
    return next((start for k in range(len(names), 0, -1)
                 if (start := "::".join(names[:k])) in rank), None)


def crossings(src, rank, rest):
    """Every use of a layer above the file's own: {file: {what it names: first line}}.

    `rank` is each module's layer, and each split file's by its module
    path. A root name that is no module (a macro, a re-export) is in no
    layer, and `lib.rs` is in the lowest, `rest`.
    """
    found = {}
    for root, _, files in os.walk(src):
        for f in sorted(files):
            if not f.endswith(".rs"):
                continue
            path = os.path.relpath(os.path.join(root, f), src).replace(os.sep, "/")
            own = rank.get(owner(module(path), rank), rest)
            text = code(path, open(os.path.join(root, f), encoding="utf-8").read())
            for line, name in named(path, text):
                what = owner(name, rank)
                if what and rank[what] > own:
                    found.setdefault(path, {}).setdefault(what, line)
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
    rest = next(i for i, layer in enumerate(layers) if layer["modules"] == "*")
    rank = dict.fromkeys(modules, rest)
    for i, layer in enumerate(layers):
        for m in layer["modules"] if i != rest else []:
            if m not in modules:
                sys.exit(f"{LISTED}: {layer['name']} lists `{m}`, which is no module of {src}")
            if rank[m] != rest:
                sys.exit(f"{LISTED}: `{m}` is in {layers[rank[m]]['name']} and in {layer['name']}")
            rank[m] = i
    for i, layer in enumerate(layers):
        for f in layer.get("files", []):
            if not os.path.isfile(os.path.join(src, f)):
                sys.exit(f"{LISTED}: {layer['name']} lists `{f}`, which is no file of {src}")
            if rank.get(top(f), i) >= i:
                sys.exit(f"{LISTED}: {layer['name']} lists `{f}`, whose module isn't in a layer below")
            if module(f) in rank:
                sys.exit(f"{LISTED}: `{f}` is listed twice, or is its module's own file")
            rank[module(f)] = i
    home = {name: layers[i]["name"] for name, i in rank.items()}
    found = crossings(src, rank, rest)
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
        own = home.get(owner(module(path), rank), layers[rest]["name"])
        print(f"{src}/{path}:{line}: names `{m}` ({home[m]}), a layer above its own ({own})")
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
