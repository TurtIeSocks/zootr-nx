"""The slot's pool: the export's rows under its options, dealt in the order
the app deals (`shuffle::deal`, `filler::settle`, `ice_traps::swap`). What
the options add takes its places, each source's filler turns into its pick,
rupees turn into ammo, and traps take their share."""

from collections import Counter

from Options import OptionError

from . import rules
from .exported import JUNK, LINES, OPTIONS, POOL, TRAP, TRAPPABLE, TURNS

# How much an ammo pack gives, each filler source's pick (by its setting,
# as a row's `source` names it), and the share of the rupees traded for ammo.
SIZES = "pack-sizes"
TRADED = "rupees-for-ammo"
# The source of the rupees that come in for keys, and for a cow's bottle.
KEYS = "filler-keys"
# How to make room for what settings add, in the app's words.
NEEDS_ROOM = "turn on Chests, whose rupees make room for what settings add"
USUAL = {entry["id"]: entry["default"] for entry in OPTIONS}


def counted(rows, held, values: dict = USUAL) -> list:
    """`rows` with each count read as its sum: the row's `count` plus each
    of its `adds` that `held` keeps, never below 0. A count that names a
    setting is that one's value in `values`. Rows that come to 0
    are left out. The key chests' row goes below 0 where the pool holds
    more keys: each takes a rupee that filled in for another item, then a
    chest's own. An `idle` row isn't idle once the setting it's `woken` by
    is on."""
    count = lambda part: rules.number(part["count"], values)
    sums = [count(row) + sum(count(add) for add in row.get("adds", []) if held(add)) for row in rows]
    for at, row in enumerate(rows):
        if "source" not in row:
            continue
        same = [i for i, other in enumerate(rows) if other["item"] == row["item"] and i != at]
        spares = [i for i in same if rows[i].get("source") == row["source"]]
        spares += [i for i in same if rows[i].get("junk") and "source" not in rows[i]]
        for i in spares:
            owed = min(-sums[at], sums[i])
            if owed > 0:
                sums[at] += owed
                sums[i] -= owed
    settled = [{**row, "count": count} for row, count in zip(rows, sums) if count > 0]
    for row in settled:
        if values.get(row.pop("woken", None)):
            row.pop("idle", None)
    return settled


def sized(item: str, size: str) -> str:
    """`item` as the pool holds it at Pack Sizes `size`."""
    return TURNS["packs"].get(size, {}).get(item, item)


def rupee(junk: Counter) -> tuple | None:
    """The slot of the cheapest rupee left in `junk`, a chest's own before
    one a filler source brought: that one's pick is still to come."""
    left = [slot for slot, count in junk.items() if count > 0]
    return min(left, key=lambda slot: (JUNK.index(slot[0]), slot[1] or ""), default=None)


def spare(slots: Counter) -> tuple | None:
    """What an added item takes with no rupee left, as `pool::spare`: a
    Recovery Heart, then ammo. The last of a kind stays, since a check can
    need it."""
    heart = TURNS["brings"]["recovery-heart"]
    hearts = [slot for slot, count in slots.items() if slot[0] == heart and count > 0]
    if hearts:
        return min(hearts, key=lambda slot: slot[1] or "")
    return next(((item, None) for item in TURNS["ammo"] if slots[item, None] > 1), None)


def traded(rows, size: str = "vanilla") -> Counter:
    """The slots `rows` hold at Pack Sizes `size`, each its item and the
    source that filled it: each `added` item in place of the cheapest rupee
    left among the `junk` rows (a chest's, not a pot's), in row order, or
    of what the pool can `spare`. A cow's rupee comes in after the trade, so
    it's no junk, but a key's `copy` comes later still and can take it: last
    of all, an added item takes the rupee that copy would have. One that
    finds none refuses the seed, as the app's deal does."""
    slots, junk, late = Counter(), Counter(), Counter()
    added, copies = [], 0
    for row in rows:
        item, count = sized(row["item"], size), row["count"]
        if row.get("added"):
            added += [item] * count
            continue
        slots[item, row.get("source")] += count
        if row.get("junk"):
            junk[item, row.get("source")] += count
        elif row.get("source") == KEYS:
            late[item, KEYS] += count
        copies += count if row.get("copy") else 0
    left = []
    for item in added:
        slot = rupee(junk)
        if slot:
            junk[slot] -= 1
        else:
            slot = spare(slots)
        if slot is None and copies and (slot := rupee(late)):
            late[slot] -= 1
            copies -= 1
        if slot is None:
            left.append(item)
            continue
        slots[slot] -= 1
        slots[item, None] += 1
    if left:
        # Many copies of one item, as Triforce pieces, name it once.
        copies = Counter(left).items()
        named = ", ".join(item if n == 1 else f"{n} × {item}" for item, n in copies)
        raise OptionError(f"no junk left in the pool for {named}: {NEEDS_ROOM}")
    return +slots


def roomy(rows, size: str = "vanilla") -> tuple[list, list[str]]:
    """`rows` with room for what they add, then the souls Link starts with
    for it: with too little to trade, the rows no rule asks for leave the
    pool, each in its turn (`idle`), as the app's `shuffle::make_ap_room`
    has it.
    Rows even those can't fit come back whole, for `traded` to refuse."""
    idle = [row["item"] for row in sorted(rows, key=lambda row: row.get("idle", 0)) if row.get("idle")]
    for n in range(len(idle) + 1):
        started = idle[:n]
        kept = [row for row in rows if not (row.get("idle") and row["item"] in started)]
        try:
            traded(kept, size)
        except OptionError:
            continue
        return kept, started
    return rows, []


def settled(slots: Counter, values: dict, random) -> Counter:
    """The items of `slots`, each its source filled turned into the
    source's pick in `values`, then the share of the Green, Blue and Red
    Rupees `values` trades for ammo, the cheapest first. `random` picks each
    piece of ammo's kind."""
    ammo = lambda: sized(random.choice(TURNS["rolled"]), values[SIZES])
    out = Counter()
    for (item, source), count in slots.items():
        if source and values[source] != USUAL[source]:
            pick = TURNS["brings"][values[source]]
            out.update(pick or ammo() for _ in range(count))
        else:
            out[item] += count
    rupees = [item for item in TURNS["traded"] for _ in range(out[item])]
    for item in rupees[: (len(rupees) * values[TRADED] + 50) // 100]:
        out[item] -= 1
        out[ammo()] += 1
    return +out


def dealt(rows, values: dict, random) -> Counter:
    """The items `rows` deal under the options' `values`, before any turns
    to a trap."""
    return settled(traded(rows, values[SIZES]), values, random)


def every() -> Counter:
    """What the pool can hold with no options set: every row, with every
    add that gives more."""
    out = Counter()
    for (item, _), count in traded(counted(POOL, lambda add: rules.number(add["count"], USUAL) > 0)).items():
        out[item] += count
    return out


def trapped(counts: Counter, share: list[int], random, asked: frozenset = frozenset()) -> Counter:
    """`counts` with `share` of what a trap may take (rounded up) turned to
    traps, picked by `random`. It takes nothing a goal has `asked` for."""
    n, d = share
    pieces = sorted(item for item in counts.elements() if item in TRAPPABLE - asked)
    traps = -(-len(pieces) * n // d)
    out = counts.copy()
    for item in random.sample(pieces, traps):
        out[item] -= 1
    out[TRAP] += traps
    return +out


def lined(counts: Counter) -> Counter:
    """`counts` with each line's levels named by the line."""
    out = Counter()
    for item, count in counts.items():
        out[LINES.get(item, item)] += count
    return out
