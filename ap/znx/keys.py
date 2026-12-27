"""Keys the rows keep in their own dungeon (`keys-own-dungeon`,
`boss-keys-own-dungeon`), as the app's `KeyModes::pinned` and
`layouts::Pick` have them.

A pinned copy lands inside its dungeon. Where the counting rules leave a
dungeon's small keys fewer spots than copies, the world lays them: one at
each check of a layout the export drew, whose rules take the place of the
counting rules' key needs there. The app reads the layout back off where
the keys lie, so the seed carries nothing more.
"""

from collections import Counter
from dataclasses import dataclass

from Options import OptionError

from .exported import OPTIONS, WORLD

# Each key copy a row keeps inside, by name: its dungeon, the options that
# pin it (`when`), and for a small key how it comes (`form`), which names
# its dungeon's pool of layouts.
PINS = WORLD["pins"]
# The options a world lays any dungeon with (`when`), the places past a
# boss door (`past`), then each dungeon a seed lays: the setting words its
# pools hold under (`needs`), its places before the boss door, and a pool
# of layouts for each form. A layout has the checks its keys lie at, the
# rule of each place that asks anything under it, and the boss door's at
# each age.
LAYOUTS = WORLD["layouts"]
# Past a boss door a check's own rule asks no key, the door does: none
# there is a spot a key waits at.
PAST = frozenset(LAYOUTS["past"])
# Each option as the player reads it, a set's members under its name.
LABELS = {entry["id"]: entry["label"] for entry in OPTIONS} | {
    option["id"]: f"{entry['label']}: {option['label']}"
    for entry in OPTIONS
    if entry["kind"] == "set"
    for option in entry["options"]
}
CHECKS = {check["name"]: check for check in WORLD["checks"]}
# Each dungeon's checks: what a pinned copy may land at.
INSIDE: dict[str, list] = {}
for check in WORLD["checks"]:
    INSIDE.setdefault(check.get("dungeon"), []).append(check)


def pinned(world) -> dict[str, str]:
    """The dungeon of each key copy `world` deals and its options keep
    inside."""
    return {
        name: pin["dungeon"]
        for name, pin in PINS.items()
        if world.dealt[name] and world.fold(pin["when"]) is True
    }


def smalls(dungeon: str) -> frozenset[str]:
    """Every name `dungeon`'s small keys go by: a key's, and their ring's."""
    return frozenset(name for name, pin in PINS.items() if pin["dungeon"] == dungeon and "form" in pin)


def stripped(tree, keys: frozenset):
    """A folded `tree` with each count of `keys` met."""
    if isinstance(tree, bool):
        return tree
    for key in ("all", "any", "of"):
        if key in tree:
            return {**tree, key: [stripped(part, keys) for part in tree[key]]}
    return True if keys.intersection(tree["items"]) else tree


def met(tree, keys: frozenset, held: int) -> bool:
    """Whether Link meets a folded `tree` with `held` of `keys` and every
    other item."""
    if isinstance(tree, bool):
        return tree
    if "all" in tree:
        return all(met(part, keys, held) for part in tree["all"])
    if "any" in tree:
        return any(met(part, keys, held) for part in tree["any"])
    if "of" in tree:
        return sum(met(part, keys, held) for part in tree["of"]) >= tree["count"]
    return tree["count"] <= held or not keys.intersection(tree["items"])


def room(asking: list[int]) -> int:
    """How many keys have a spot to wait at, where `asking[k]` spots ask
    `k` keys: the spots that ask `k` or fewer hold the first `k + 1`, as
    the app's `key_counts::room_in`."""
    spots = count = 0
    for k, n in enumerate(asking):
        spots += n
        if spots <= k:
            break
        count += 1
    return count


def laid(world) -> dict[str, str]:
    """Each dungeon `world` lays, with the small key copy it deals: those
    whose copies its options keep inside, where the counting rules leave
    them fewer spots than copies. A spot is a check of the dungeon before
    its boss door that may hold the copy, and asks the fewest copies that
    meet its rule with every other item in hand. The options alone say, as
    the app's `layouts::Pick::laid`, so both lay the same dungeons."""
    if world.fold(LAYOUTS["when"]) is not True:
        return {}
    out = {}
    for key, dungeon in world.pinned.items():
        if "form" not in PINS[key]:
            continue
        keys, copies = smalls(dungeon), world.dealt[key]
        asking = [0] * copies
        for check in filter(world.holds, INSIDE[dungeon]):
            if key in check["forbid"]:
                continue
            rules = [world.fold(spot["rule"]) for spot in check["at"] if spot["place"] not in PAST]
            fewest = next((k for k in range(copies) if any(met(rule, keys, k) for rule in rules)), None)
            if fewest is not None:
                asking[fewest] += 1
        if room(asking) < copies:
            out[dungeon] = key
    return out


def planned(world) -> set[str]:
    """Every check the player's own plando names."""
    blocks = getattr(world.options, "plando_items", None)
    return {name for block in (blocks.value if blocks else ()) for name in block.locations}


def unplanned(world) -> None:
    """Refuses a copy the options keep inside its dungeon that plando made.
    `world` lays its own or holds them back for `pre_fill`, so any placed or
    pooled before that is one more than the seed deals."""
    kept = dict(world.pinned)
    for key, dungeon in world.pinned.items():
        if "form" in PINS[key]:
            kept |= dict.fromkeys(smalls(dungeon), dungeon)
    lain = {name for lay in world.lays.values() for name in lay.layout["checks"]}
    placed = [
        location.item
        for location in world.multiworld.get_filled_locations()
        if location.player != world.player or location.name not in lain
    ]
    for item in placed + world.multiworld.itempool:
        if item.player == world.player and item.name in kept:
            dungeon = kept[item.name]
            raise OptionError(f"{item.name}: plando can't set it while these options keep {dungeon}'s keys inside")


@dataclass(frozen=True)
class Lay:
    """A dungeon's small keys as one world lays them: a copy locked at
    each of a layout's checks, and the layout's rules in place of the
    counting rules' key needs, before the boss door and at it."""

    # The copy the world deals, and every name the dungeon's go by.
    key: str
    names: frozenset
    # The dungeon's places before its boss door.
    places: frozenset
    layout: dict

    def rule(self, world, tree, asks):
        """`tree` with its own counts of the keys met, and what the layout
        `asks` there."""
        return {"all": [stripped(world.fold(tree), self.names), asks]}

    def at(self, world, at: list) -> list:
        """`at` with each spot before the boss door under the layout."""
        parts = self.layout["parts"]
        return [
            {**spot, "rule": self.rule(world, spot["rule"], parts.get(spot["place"], True))}
            if spot["place"] in self.places
            else spot
            for spot in at
        ]

    def door(self, world, age: str, tree):
        """The boss door's rule from `age`'s side under the layout."""
        return self.rule(world, tree, self.layout["door"].get(age, True))

    def fits(self, world, regions: dict) -> bool:
        """Whether `world` can lay it: a copy for each of its checks, each
        held with a way in, and none the player excluded or planned."""
        rows = [CHECKS[name] for name in self.layout["checks"]]
        taken = world.options.exclude_locations.value | planned(world)
        return len(rows) == world.dealt[self.key] and all(
            world.holds(row)
            and not row["unprovable"]
            and row["name"] not in taken
            and self.key not in row["forbid"]
            and world.spots(self.at(world, row["at"]), regions)
            for row in rows
        )


def unrolled(what: str, tries: int, turned: Counter) -> str:
    """Why no roll of `what` was kept in `tries`, by what `turned` most of
    them down: a dungeon with a key kept inside out of reach, or None."""
    dungeon = turned.most_common(1)[0][0]
    if dungeon:
        return f"{dungeon}: no {what} left a way to each key kept inside it in {tries} rolls"
    return f"no {what} beat the seed in {tries} rolls"


def named(word: str) -> str:
    """A toggle's setting word as the player reads it: its option, on or
    off."""
    option, _, value = word.partition("=")
    return f"{LABELS[option]} {value or 'on'}"


def lays(world, regions: dict) -> dict[str, Lay]:
    """Each dungeon `world` lays, by the layout it drew of those that fit.
    A dungeon's pools hold only under the options they were drawn and
    checked with: a world outside them is refused."""
    out = {}
    for dungeon, key in laid(world).items():
        table = LAYOUTS["dungeons"].get(dungeon, {})
        for word in table.get("needs", ()):
            if world.fold({"setting": word}) is not True:
                raise OptionError(f"{dungeon}: its small keys stay inside only with {named(word)}")
        places = frozenset(table.get("places", ()))
        pool = [Lay(key, smalls(dungeon), places, layout) for layout in table.get(PINS[key]["form"], ())]
        fits = [i for i, lay in enumerate(pool) if lay.fits(world, regions)]
        if not fits:
            raise OptionError(f"{dungeon}: no layout of its small keys fits these options")
        out[dungeon] = pool[draw(world, dungeon, fits)]
    return out


def draw(world, dungeon: str, fits: list[int]) -> int:
    """One of the layouts that fit, by its place in `dungeon`'s pool."""
    return world.random.choice(fits)
