"""Rule trees from world.json, as AP access rules.

A tree is `true`, `false`, `{items, count}`, `{setting}`, `{all}`,
`{any}`, `{goal}` or `{of, count}`: at least that many of the parts, which
only a player's own goal asks. Settings fold to constants for the player
first, a count that names one with them, and a goal to its own rule.
"""

from collections.abc import Callable
from functools import wraps

from BaseClasses import CollectionState

Rule = Callable[[CollectionState], bool]


def once(read):
    """`read`, asked once for each tree: the export shares a rule many
    places hold, so a world asks for the same ones again and again. `seen`
    keeps the answers, for one `by` alone, and each tree with its answer,
    so no other tree takes its id."""

    @wraps(read)
    def reader(tree, by, seen: dict | None = None):
        if isinstance(tree, bool):
            return read(tree, by, seen)
        seen = {} if seen is None else seen
        if id(tree) not in seen:
            seen[id(tree)] = tree, read(tree, by, seen)
        return seen[id(tree)][1]

    return reader


def held(word: str, settings: dict) -> bool:
    """A setting word: a toggle's id, or `id=value` for a choice's option,
    a number's value or a toggle's `on` or `off`."""
    setting, _, value = word.partition("=")
    current = settings[setting]
    if not value:
        return bool(current)
    if isinstance(current, bool):
        return current == (value == "on")
    return str(current) == value


def number(count: int | str, settings: dict) -> int:
    """`count`, or the value of the setting it names."""
    return settings[count] if isinstance(count, str) else count


@once
def fold(tree, settings: dict, seen: dict):
    """`tree` with its settings read from `settings`: `True`, `False`, or a
    smaller tree."""
    if isinstance(tree, bool):
        return tree
    if "setting" in tree:
        return held(tree["setting"], settings)
    if "goal" in tree:
        return fold(settings[tree["goal"]], settings, seen)
    if "of" in tree:
        parts = [fold(part, settings, seen) for part in tree["of"]]
        count = tree["count"] - parts.count(True)
        rest = [part for part in parts if not isinstance(part, bool)]
        if count <= 0 or count > len(rest):
            return count <= 0
        if count in (1, len(rest)):
            key = "all" if count == len(rest) else "any"
            return rest[0] if len(rest) == 1 else {key: rest}
        return {"of": rest, "count": count}
    for key, absorbs in (("all", False), ("any", True)):
        if key in tree:
            parts = [fold(part, settings, seen) for part in tree[key]]
            if absorbs in parts:
                return absorbs
            identity = not absorbs
            rest = [part for part in parts if part is not identity]
            if not rest:
                return identity
            return rest[0] if len(rest) == 1 else {key: rest}
    return {**tree, "count": number(tree["count"], settings)}


@once
def lined(tree, levels: dict, seen: dict):
    """`tree` read with progressive items on: one of some levels of a line,
    the lowest the nth, is n of the line or its levels' events, as the
    export checks (`ap::rule::lined`)."""
    if isinstance(tree, bool):
        return tree
    for key in ("all", "any"):
        if key in tree:
            return {key: [lined(part, levels, seen) for part in tree[key]]}
    if "of" in tree:
        return {**tree, "of": [lined(part, levels, seen) for part in tree["of"]]}
    if tree["count"] == 1:
        for line, steps in levels.items():
            at = [next((i for i, s in enumerate(steps) if name in s), None) for name in tree["items"]]
            if None not in at:
                events = {e for step in steps for e in step[1:]}
                return {"items": sorted(events | {line}), "count": min(at) + 1}
    return tree


def names(tree) -> set[str]:
    """Every item and event a folded `tree` names."""
    if isinstance(tree, bool):
        return set()
    for key in ("all", "any", "of"):
        if key in tree:
            return set().union(*(names(part) for part in tree[key]))
    return set(tree["items"])


@once
def closure(tree, player: int, seen: dict) -> Rule:
    if isinstance(tree, bool):
        return lambda state: tree
    if "all" in tree:
        parts = [closure(part, player, seen) for part in tree["all"]]
        return lambda state: all(part(state) for part in parts)
    if "any" in tree:
        parts = [closure(part, player, seen) for part in tree["any"]]
        return lambda state: any(part(state) for part in parts)
    if "of" in tree:
        parts, count = [closure(part, player, seen) for part in tree["of"]], tree["count"]
        return lambda state: sum(part(state) for part in parts) >= count
    names, count = tree["items"], tree["count"]
    if len(names) == 1:
        name = names[0]
        return lambda state: state.has(name, player, count)
    return lambda state: state.has_from_list(names, player, count)
