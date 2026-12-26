"""A player's own goal for the rainbow bridge or Ganon's Boss Key: typed
text in the app's goal language (`4 of medallions or item:hearts*10`), read
into the rule it asks (`ap::export::goals` writes each word's)."""

from collections.abc import Callable, Iterator
from math import comb

from Options import OptionError

from . import rules
from .exported import OPTIONS, WORLD

GOALS = WORLD["goals"]
WORDS = GOALS["words"]
GROUPS = GOALS["groups"]
LABELS = {entry["id"]: entry["label"] for entry in OPTIONS}


class BadGoal(ValueError):
    """What's wrong with a goal's text."""


class Reader:
    """A goal's text, read a word at a time. Each part read is its tree, as
    `lang::parse_as` builds it, and how many words it makes with each `N of`
    written out as every way to pick, which the game's data holds."""

    def __init__(self, text: str) -> None:
        for mark in "(),":
            text = text.replace(mark, f" {mark} ")
        self.tokens = text.split()
        # The words it names, less any count.
        self.named: list[str] = []

    def next(self) -> str | None:
        return self.tokens[0] if self.tokens else None

    def whole(self) -> tuple:
        part = self.either()
        if self.tokens:
            raise BadGoal(f"unexpected `{self.tokens[0]}`")
        return part

    def either(self) -> tuple:
        return self.joined("or", "any", self.both)

    def both(self) -> tuple:
        return self.joined("and", "all", self.one)

    def joined(self, word: str, key: str, read: Callable[[], tuple]) -> tuple:
        parts = [read()]
        while self.next() == word:
            self.tokens.pop(0)
            parts.append(read())
        if len(parts) == 1:
            return parts[0]
        return {key: [tree for tree, _ in parts]}, sum(size for _, size in parts)

    def one(self) -> tuple:
        if not self.tokens:
            raise BadGoal("ends early")
        token = self.tokens.pop(0)
        if token == "(":
            part = self.either()
            self.close()
            return part
        if token in (")", ",", "and", "or", "of"):
            raise BadGoal(f"unexpected `{token}`")
        if self.next() == "of":
            self.tokens.pop(0)
            if not (token.isascii() and token.isdigit()):
                raise BadGoal(f"`{token} of` needs a number")
            return self.some(int(token))
        return self.word(token), 1

    def close(self) -> None:
        if self.next() != ")":
            raise BadGoal("missing `)`")
        self.tokens.pop(0)

    def some(self, n: int) -> tuple:
        """The set after `N of`: a group, or parts in brackets."""
        if not self.tokens:
            raise BadGoal(f"`{n} of` ends early")
        token = self.tokens.pop(0)
        if token == "(":
            parts = [self.either()]
            while self.next() == ",":
                self.tokens.pop(0)
                parts.append(self.either())
            self.close()
        elif token in GROUPS:
            parts = [(self.word(word), 1) for word in GROUPS[token]]
        else:
            raise BadGoal(f"no group `{token}`: the groups are {', '.join(GROUPS)}")
        of, most = len(parts), GOALS["most"]
        if not 1 <= n <= of:
            raise BadGoal(f"`{n} of` {of}: it takes 1 to {of}")
        if comb(of, n) > most["ways"]:
            raise BadGoal(f"`{n} of` {of} makes {comb(of, n)} ways, past the most, {most['ways']}")
        size = sum(size for _, size in parts) * comb(of - 1, n - 1)
        if size > most["words"]:
            raise BadGoal(f"`{n} of` {of} makes {size} words, past the most, {most['words']}")
        return {"of": [tree for tree, _ in parts], "count": n}, size

    def word(self, token: str):
        name, star, count = token.partition("*")
        row = WORDS.get(name)
        if row is None:
            raise BadGoal(f"unknown word `{token}`")
        if star and not row["counted"]:
            raise BadGoal(f"`{token}`: `{name}` takes no count")
        if star and not (count.isascii() and count.isdigit() and 0 < int(count) < 1 << 16):
            raise BadGoal(f"`{token}` needs a count above 0")
        self.named.append(name)
        n = int(count) if star else 1
        last = len(row["rules"])
        return row["rules"][n - 1] if n <= last else more(row["rules"][-1], n - last)


def more(tree, by: int):
    """`tree` asking `by` more of each item (`ap::export::goals::more`)."""
    if isinstance(tree, bool) or "setting" in tree:
        return tree
    for key in ("all", "any"):
        if key in tree:
            return {key: [more(part, by) for part in tree[key]]}
    return {**tree, "count": tree["count"] + by}


def asked(values: dict) -> Iterator[tuple[str, dict, list[str]]]:
    """Each goal the gates in `values` wait on: its option, its rule, and
    the words it names. A bad one is refused by name."""
    for goal, gate in GOALS["gates"].items():
        if not rules.held(gate, values):
            continue
        reader = Reader(values[goal])
        try:
            tree, _ = reader.whole()
        except BadGoal as wrong:
            raise OptionError(f"{LABELS[goal]} `{values[goal]}`: {wrong}") from None
        yield goal, tree, reader.named


def forced(values: dict) -> dict:
    """What the goals' words turn on: a token counts only while Gold
    Skulltulas deals them."""
    return {id_: True for _, _, named in asked(values) for word in named for id_ in WORDS[word].get("forces", [])}


def words(values: dict) -> dict:
    """Each goal's rule by its option, as rules read it (`rules.fold`): one
    no gate waits on never holds."""
    return {**dict.fromkeys(GOALS["gates"], False), **{goal: tree for goal, tree, _ in asked(values)}}
