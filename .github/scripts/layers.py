#!/usr/bin/env python3
"""Fails when a file of the library names a module of a crate above its own.

The library is coming apart into crates. `.github/layers.txt` lists them,
the lowest first, and each one's modules. Until a crate's modules move out,
the compiler lets any file name any module. A use of a crate above is a tie
to cut before the move, and `.github/layers-up.txt` lists the ones left.

  .github/scripts/layers.py            check every file
  .github/scripts/layers.py --since R  check only the files changed since R
  .github/scripts/layers.py --write    bring the list up to date

A new use in an open crate goes on the list with `--write`, so the PR shows
it. A crate marked `(closed)` has had its ties cut, and takes none.

A use is a `crate::` or `super::` path in a file's code, each path of a
`{...}` group counted. Comments, string literals and tests don't count.
Tests are a `tests.rs`, a file under a `tests` folder and an item under
`#[cfg(test)]`.

`python3 -m doctest .github/scripts/layers.py` runs the examples below.
"""
import argparse
import os
import re
import subprocess
import sys

SRC = "crates/zootr/src"
CRATES = ".github/layers.txt"
LISTED = ".github/layers-up.txt"
CLOSED = "(closed)"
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


def top(path):
    """The top-level module a file, from the source folder, belongs to.

    >>> top("map/sketch.rs"), top("silver.rs")
    ('map', 'silver')
    """
    return path.split("/")[0].removesuffix(".rs")


def lines(text):
    """A list file's lines, without comments and blank ones.

    >>> lines("# a comment\\n\\nlow: a b  # why\\n")
    ['low: a b']
    """
    return [line for raw in text.splitlines() if (line := raw.split("#")[0].strip())]


def crates(text):
    """The crates, the lowest first: each module's crate, each crate's rank, and the closed ones.

    >>> crates("low (closed): a b\\nhigh: c")
    ({'a': 'low', 'b': 'low', 'c': 'high'}, {'low': 0, 'high': 1}, {'low'})
    >>> crates("low: a\\nhigh: a")
    Traceback (most recent call last):
    SystemExit: .github/layers.txt: `a` is in low and in high
    """
    home, rank, closed = {}, {}, set()
    for line in lines(text):
        name, _, modules = line.partition(":")
        if name.endswith(CLOSED):
            name = name.removesuffix(CLOSED).strip()
            closed.add(name)
        rank[name] = len(rank)
        for m in modules.split():
            if m in home:
                sys.exit(f"{CRATES}: `{m}` is in {home[m]} and in {name}")
            home[m] = name
    return home, rank, closed


def ties(path, text, home, rank):
    """What a file names of the crates above its own: {module: first line}.

    A name in no crate is a macro or a re-export of the root, not a module.

    >>> home, rank = {"a": "low", "b": "low", "c": "high"}, {"low": 0, "high": 1}
    >>> ties("a/x.rs", "use crate::{b, c::d};\\nuse crate::c;\\ncrate::needs!();", home, rank)
    {'c': 1}
    >>> ties("c.rs", "use crate::a;", home, rank)
    {}
    """
    found = {}
    for line, name in named(path, code(path, text)):
        what = name.split("::")[0]
        if what in home and rank[home[what]] > rank[home[top(path)]]:
            found.setdefault(what, line)
    return found


def judge(found, listed, home, closed):
    """What is wrong with the ties `found`, against the ones `listed`, each a (file, module):
    the ones a closed crate takes, the ones to list, and the listed ones that are gone.

    >>> home, closed = {"a": "low", "b": "mid", "c": "high"}, {"low"}
    >>> judge({("a.rs", "c"), ("b.rs", "c")}, set(), home, closed)
    ([('a.rs', 'c')], [('b.rs', 'c')], [])
    >>> judge({("b.rs", "c")}, {("b.rs", "c")}, home, closed)
    ([], [], [])
    >>> judge(set(), {("b.rs", "c")}, home, closed)
    ([], [], [('b.rs', 'c')])

    Listing a closed crate's tie by hand doesn't let it in:

    >>> judge({("a.rs", "c")}, {("a.rs", "c")}, home, closed)
    ([('a.rs', 'c')], [], [])
    """
    shut = {tie for tie in found if home[top(tie[0])] in closed}
    return sorted(shut), sorted(found - listed - shut), sorted(listed - found)


def touched(since):
    """The source files changed since `since`, from the source folder. None for all of
    them: a change to the crates or the list can be about any file."""
    diff = subprocess.run(["git", "diff", "--name-only", "--no-renames", since, "--", SRC, CRATES, LISTED],
                          capture_output=True, text=True, check=True).stdout.split("\n")
    if CRATES in diff or LISTED in diff:
        return None
    return {f.removeprefix(SRC + "/") for f in diff if f.endswith(".rs")}


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--since", metavar="R", help="check only the files changed since this revision")
    ap.add_argument("--write", action="store_true", help="bring the list up to date")
    args = ap.parse_args()
    home, rank, closed = crates(read(CRATES))
    names = [f"{name} {CLOSED}" if name in closed else name for name in rank]
    only = touched(args.since) if args.since else None
    files = sorted(os.path.relpath(os.path.join(root, f), SRC).replace(os.sep, "/")
                   for root, _, fs in os.walk(SRC) for f in fs if f.endswith(".rs"))
    missing = sorted({top(f) for f in files if only is None or f in only} - home.keys())
    if missing:
        sys.exit(f"{CRATES} has no line for: {' '.join(missing)}\nAdd each to the lowest crate that fits. "
                 f"A crate may use the ones before it: {', '.join(names)}")
    where = {(f, m): line for f in files if only is None or f in only
             for m, line in ties(f, read(os.path.join(SRC, f)), home, rank).items()}
    text = read(LISTED)
    listed = {tuple(line.split()) for line in lines(text)}
    shut, new, gone = judge(set(where), {t for t in listed if only is None or t[0] in only}, home, closed)
    if args.write:
        kept = "".join(line + "\n" for line in text.splitlines() if line.startswith("#"))
        with open(LISTED, "w", encoding="utf-8") as f:
            f.write(kept + "".join(f"{file} {m}\n" for file, m in sorted(listed - set(gone) | set(new))))
        print(f"{LISTED}: {len(new)} added, {len(gone)} taken off")
        new = gone = []
    for f, m in shut + new:
        own = home[top(f)]
        print(f"{SRC}/{f}:{where[f, m]}: {own}{' (closed)' * (own in closed)} names `{m}` of {home[m]}, a crate above it")
    for f, m in gone:
        print(f"{LISTED}: {SRC}/{f} no longer names `{m}`")
    if shut:
        print("\nA closed crate takes no use of a crate above it. Move what it uses down, or the code that uses it up.")
    if new:
        print("\nMove what it uses down a crate, or the code that uses it up. If neither fits this change:"
              "\n  .github/scripts/layers.py --write")
    elif gone:
        print("\nTies cut. Take them off the list: .github/scripts/layers.py --write")
    if shut or new or gone:
        sys.exit(1)
    print(f"{len(where)} uses of a crate above, all listed" if only is None else f"{len(only)} changed files, no new use")


if __name__ == "__main__":
    main()
