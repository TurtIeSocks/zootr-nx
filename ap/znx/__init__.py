"""Ocarina of Time (znx): the Switch 2 remake through zootr-nx.

The world only evaluates what `zootr ap export` wrote to `data/`: the
places, exits and checks of our logic, the pool and the options.
"""

import os
from collections import Counter
from typing import Any

from BaseClasses import CollectionState, Item, ItemClassification, Location, LocationProgressType, Region, Tutorial
from Fill import fill_restrictive
from Options import OptionError
from worlds.AutoWorld import WebWorld, World

from . import doors, prices, rewards, rules, spawns, split, stones
from .exported import (
    CLASSES,
    COMPAT,
    DEDICATED,
    HASHES,
    ITEM_NAME_TO_ID,
    JUNK,
    LEVELS,
    LINES,
    LOCATION_NAME_TO_ID,
    OPTIONS,
    POOL,
    SHARES,
    TRAP,
    WORLD,
)
from .options import ZnxOptions, attr, setting_values
from .output import GAME, ZnxContainer, placement

VICTORY = WORLD["goal"]
ICE_TRAPS = "ice-traps"
PROGRESSIVE = "progressive-items"
MAPS = "maps-compasses"
# Each map and compass copy's dungeon, by its name.
COPIES = WORLD["copies"]
# Whether a pick lets a copy of dungeon `own` land at a check in dungeon
# `at` (None outside every dungeon), as the app's `narrowing::lands`.
LANDS = {
    "own-dungeon": lambda own, at: at == own,
    "any-dungeon": lambda own, at: at is not None,
    "overworld": lambda own, at: at is None,
}



def counted(rows, held) -> list:
    """`rows` with each count read as its sum: the row's `count` plus each
    of its `adds` that `held` keeps, never below 0. Rows that come to 0
    are left out."""
    out = []
    for row in rows:
        count = max(0, row["count"] + sum(add["count"] for add in row.get("adds", []) if held(add)))
        if count:
            out.append({**row, "count": count})
    return out


def dealt(rows) -> tuple[Counter, Counter]:
    """The items `rows` hold, each `added` one in place of the cheapest
    rupee left among the `junk` rows (a chest's, not a pot's), in row
    order; and those of them a trap may take. One with no rupee left
    refuses the seed, as the app's deal does."""
    counts, takeable, trappable = Counter(), Counter(), Counter()
    trappable_junk = set()
    added = []
    for row in rows:
        item, count = row["item"], row["count"]
        if row.get("added"):
            added += [item] * count
        else:
            counts[item] += count
        if row.get("junk"):
            takeable[item] += count
        if row.get("trappable"):
            trappable[item] += count
            if row.get("junk"):
                trappable_junk.add(item)
    left = []
    for item in added:
        rupee = next((j for j in JUNK if takeable[j] > 0), None)
        if rupee is None:
            left.append(item)
            continue
        takeable[rupee] -= 1
        counts[rupee] -= 1
        counts[item] += 1
        if rupee in trappable_junk:
            trappable[rupee] -= 1
    if left:
        raise OptionError(f"no junk rupee left in the pool for {', '.join(left)}: turn on Chests")
    return +counts, +trappable


def traded(rows) -> Counter:
    """The items `rows` hold after the trade."""
    return dealt(rows)[0]


def trapped(counts: Counter, trappable: Counter, share: list[int], random) -> Counter:
    """`counts` with `share` of `trappable` (rounded up) turned to traps,
    picked by `random`."""
    n, d = share
    pieces = sorted(trappable.elements())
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


def spelled(counts: dict, holds, progressive: bool) -> dict:
    """The items of a start inventory with each name of the other progressive
    mode spelled as this one's, so logic counts them. On, a level's name is
    its line's copies up to it (Longshot is two Progressive Hookshots);
    off, a line's copies are its first levels. Only levels the options keep
    are spelled: the rest are never dealt."""
    out = {}
    for name, count in counts.items():
        spelling = {name: count}
        if progressive and name in LINES:
            held = [level["names"][0] for level in LEVELS[LINES[name]] if holds(level)]
            if name in held:
                spelling = {LINES[name]: held.index(name) + 1}
        elif not progressive and name in LEVELS:
            held = [level["names"][0] for level in LEVELS[name] if holds(level)]
            spelling = {level: 1 for level in held[:count]}
        for item, n in spelling.items():
            # Two spellings of one item name it once; a higher level holds
            # the ones below.
            out[item] = max(out.get(item, 0), n)
    return out


def kept(holds) -> dict:
    """Each line's levels the options `holds` keeps, each its names, as
    `rules.lined` reads them. A level they drop is never dealt: its names
    go with the next level kept, so a rule naming it reads as that one."""
    out = {}
    for line, levels in LEVELS.items():
        out[line], names = [], []
        for level in levels:
            names += level["names"]
            if holds(level):
                out[line].append(names)
                names = []
    return out


def forced(values: dict) -> dict:
    """`values` with what each picked choice and each toggle that's on
    forces written in, as the app and our seed do
    (`settings::with_picks`): Adult opens the Door of Time and the forest,
    and Ruto in Jabu-Jabu moves King Zora."""
    out = dict(values)
    for entry in OPTIONS:
        value = values.get(entry["id"])
        picked = entry if value is True else next((o for o in entry.get("options", []) if o["id"] == value), {})
        for word in picked.get("forces", []):
            setting, _, pick = word.partition("=")
            out[setting] = pick or True
    return out


def rolled(values: dict, random) -> dict:
    """`values` with each option the world rolls (its `rolls`) turned to
    one of those, picked by `random`, so the slot's settings carry the
    roll: Fortress Keys Mixed deals Rings or Keysanity, as the app rolls
    it from the seed. A split option stays, and each part gets a word of
    its own (`split.parts`)."""
    out = dict(values)
    for entry in OPTIONS:
        picked = next((o for o in entry.get("options", []) if o["id"] == values.get(entry["id"])), None)
        if picked and "rolls" in picked:
            out[entry["id"]] = random.choice(picked["rolls"])
    return {**out, **split.parts(out, random)}


def age(values: dict) -> str:
    """The age these options start Link at: the first of the world's ages
    that holds, else its own."""
    held = (a["age"] for a in WORLD["ages"] if rules.fold(a["when"], values) is True)
    return next(held, WORLD["age"])


# The fewest checks Link must reach with only what he starts with. The
# app's fill tries again from new starts and doors when it runs out of
# room early, and AP's can't: a child on the trail by Dodongo's Cavern
# reaches two.
FREE = 5

# The starting checks the pinned maps and compasses leave to the main fill.
# A closed forest takes two items to leave, the Kokiri Sword and Deku Shield.
KEPT = 2


class ZnxItem(Item):
    game = GAME


class ZnxLocation(Location):
    game = GAME
    # The dungeon the check is in, None outside every dungeon.
    dungeon: str | None = None
    # The pause-map area it's in: a check's, or one's left vanilla.
    area: str | None = None


class ZnxWeb(WebWorld):
    tutorials = [
        Tutorial(
            "Multiworld Setup Guide",
            "Setting up Ocarina of Time (znx) for Archipelago.",
            "English",
            "setup_en.md",
            "setup/en",
            ["TurtIeSocks"],
        )
    ]


class ZnxWorld(World):
    """
    The Switch 2 Ocarina of Time, randomized by zootr-nx. Link wakes in
    Kokiri Forest with the world's items shuffled across chests, scrubs,
    and the songs and gifts the options add, and every other game's items
    mixed in.
    """

    game = GAME
    web = ZnxWeb()
    options_dataclass = ZnxOptions
    options: ZnxOptions
    item_name_to_id = ITEM_NAME_TO_ID
    location_name_to_id = LOCATION_NAME_TO_ID
    origin_region_name = WORLD["opening"]
    topology_present = True

    setting_values: dict[str, Any]
    # Each priced check's price, by hash, as the world rolled it.
    prices: dict[str, int]
    # What rules read: the settings, then each price's tier.
    words: dict[str, Any]
    dealt: Counter
    levels: dict
    # The door table's regions, with any door moved.
    table: "doors.Doors | None" = None
    # Each age's start, from the export's spawn table.
    starts: dict
    # Where the items it can't win without wait, when the stones read it.
    way: list[Location]

    def generate_early(self) -> None:
        values = {}
        for entry in OPTIONS:
            values.update(setting_values(entry, getattr(self.options, attr(entry["id"]))))
        # What a pick forces, before the roll and after: an adult roll opens
        # the door and the forest, a child roll nothing.
        self.setting_values = forced(rolled(forced(values), self.random))
        self.prices = prices.roll(self.setting_values, self.random)
        self.words = {**self.setting_values, **prices.words(self.prices)}
        table = WORLD["spawns"]
        rolls = self.setting_values.get(spawns.SHUFFLE)
        self.starts = spawns.roll(table, self.random) if rolls else spawns.vanilla(table)
        self.levels = kept(self.holds)
        share = SHARES[self.setting_values.get(ICE_TRAPS, "off")]
        self.dealt = trapped(*dealt(self.rows()), share, self.random)
        if self.setting_values[PROGRESSIVE]:
            self.dealt = lined(self.dealt)
        # Both inventories take either mode's names: logic reads this one's.
        for option in (self.options.start_inventory, self.options.start_inventory_from_pool):
            spelled_items = spelled(option.value, self.holds, bool(self.setting_values[PROGRESSIVE]))
            option.value.clear()
            option.value.update(spelled_items)

    def rows(self) -> list:
        """The pool's rows, each with its count under these options."""
        return counted(POOL, self.holds)

    def holds(self, row: dict) -> bool:
        """Whether these options hold `row`: a check, event, pool row or
        line's level an option adds or takes away carries `when`."""
        return "when" not in row or rules.fold(row["when"], self.words) is True

    def rule(self, tree) -> rules.Rule | None:
        tree = rules.fold(tree, self.words)
        if self.setting_values[PROGRESSIVE]:
            tree = rules.lined(tree, self.levels)
        return None if tree is True else rules.closure(tree, self.player)

    def live_places(self, exits: list) -> set[str]:
        """The places the options' exits lead to from the start. The world
        holds every place some option opens, like the dead Deku Tree under
        Adult Deku Tree, and the rest have no way in."""
        live, todo = {self.origin_region_name}, [self.origin_region_name]
        while todo:
            here = todo.pop()
            for exit_ in exits:
                if exit_["from"] == here and exit_["to"] not in live:
                    live.add(exit_["to"])
                    todo.append(exit_["to"])
        return live

    def create_regions(self) -> None:
        open_ = lambda e: rules.fold(e.get("rule", True), self.words) is not False
        exits = list(filter(open_, WORLD["exits"]))
        exits += spawns.exits(WORLD["spawns"], self.starts, WORLD["opening"], age(self.setting_values))
        layout = doors.Layout.of(self.setting_values)
        regions = {name: Region(name, self.player, self.multiworld) for name in WORLD["places"]}
        live = self.live_places(exits + list(filter(open_, doors.ways(layout))))
        regions = {name: region for name, region in regions.items() if name in live}
        self.multiworld.regions.extend(regions.values())
        for exit_ in exits:
            if exit_["from"] in regions:
                regions[exit_["from"]].connect(
                    regions[exit_["to"]], name=exit_.get("name"), rule=self.rule(exit_["rule"])
                )
        if layout.moved:
            # Each door left where it is leads to its own target, which
            # adds what it does with anything moved: a dungeon's inside.
            self.table = doors.Doors(self, regions, layout)
        else:
            doors.vanilla(self, regions)

        origin = regions[self.origin_region_name]
        for check in filter(self.holds, WORLD["checks"]):
            at = self.spots(check["at"], regions)
            if check["unprovable"] or (check["at"] and not at):
                # Our logic shows no way in, or none with these options, so
                # our fill gives it filler.
                location = self.place(check["name"], check["id"], [], regions, origin)
                location.progress_type = LocationProgressType.EXCLUDED
            else:
                location = self.place(check["name"], check["id"], at, regions, origin)
            location.dungeon = check.get("dungeon")
            location.area = check["area"]
            if check["forbid"]:
                forbid = frozenset(check["forbid"])
                location.item_rule = lambda item, forbid=forbid: (
                    item.player != self.player or item.name not in forbid
                )
        for event in filter(self.holds, WORLD["events"]):
            at = self.spots(event["at"], regions)
            if event["at"] and not at:
                # No way in with these options: never reached, not free.
                continue
            location = self.place(event["name"], None, at, regions, origin)
            location.area = event.get("area")
            location.place_locked_item(ZnxItem(event["name"], ItemClassification.progression, None, self.player))

    def spots(self, at: list, regions: dict) -> list:
        """The spots of `at` these options leave a way into."""
        return [
            spot
            for spot in at
            if spot["place"] in regions and rules.fold(spot["rule"], self.words) is not False
        ]

    def place(self, name: str, code: int | None, at: list, regions: dict, origin: Region) -> ZnxLocation:
        """A location where `at` says, or at the start when it says nowhere.
        At several places, it gets a region of its own entered from each."""
        if len(at) == 1:
            region, rule = regions[at[0]["place"]], self.rule(at[0]["rule"])
        elif not at:
            region, rule = origin, None
        else:
            region, rule = Region(name, self.player, self.multiworld), None
            self.multiworld.regions.append(region)
            for spot in at:
                regions[spot["place"]].connect(region, rule=self.rule(spot["rule"]))
        location = ZnxLocation(self.player, name, code, region)
        if rule:
            location.access_rule = rule
        region.locations.append(location)
        return location

    def create_item(self, name: str) -> ZnxItem:
        return ZnxItem(name, ItemClassification[CLASSES[name]], ITEM_NAME_TO_ID[name], self.player)

    def pool(self) -> Counter:
        """The items these options deal, as the app's deal counts them."""
        return self.dealt

    def create_items(self) -> None:
        # A copy the maps-compasses pick pins to a region waits for
        # `pre_fill`, off the pool the main fill deals.
        pinned = self.setting_values.get(MAPS) in LANDS
        self.pre_fill_items = []
        for item, count in self.pool().items():
            made = [self.create_item(item) for _ in range(count)]
            if pinned and item in COPIES:
                self.pre_fill_items += made
            else:
                self.multiworld.itempool += made

    def get_pre_fill_items(self) -> list[Item]:
        # An item link's group world never creates items.
        return getattr(self, "pre_fill_items", [])

    def pre_fill(self) -> None:
        """The dungeon rewards where their picks put them, then each pinned
        map and compass copy at a check its pick lets it land at: Own
        Dungeon a dungeon at a time, the others all at once. `KEPT` starting
        checks, any of them, stay open for the main fill."""
        rewards.place(self)
        lands = LANDS.get(self.setting_values.get(MAPS))
        if not lands:
            return
        state = self.whole_pool()
        own = self.setting_values[MAPS] == "own-dungeon"
        groups: dict[str | None, list[Item]] = {}
        for item in self.pre_fill_items:
            groups.setdefault(COPIES[item.name] if own else None, []).append(item)
        starting = self.starting_checks()
        kept = self.random.sample(starting, min(KEPT, len(starting)))
        for dungeon, items in groups.items():
            spots = [
                location
                for location in self.multiworld.get_unfilled_locations(self.player)
                if location.address is not None and location not in kept and lands(dungeon, location.dungeon)
            ]
            self.random.shuffle(spots)
            fill_restrictive(
                self.multiworld, state.copy(), spots, items, single_player_placement=True, lock=True, allow_excluded=True
            )

    def get_filler_item_name(self) -> str:
        # One our deal has too. An item link's group world has no options
        # set: every row, with every add that gives more.
        counts = traded(counted(POOL, lambda add: add["count"] > 0)) if not hasattr(self, "dealt") else self.pool()
        filler = Counter({item: n for item, n in counts.items() if CLASSES[item] == "filler"})
        return filler.most_common(1)[0][0]

    def set_rules(self) -> None:
        self.multiworld.completion_condition[self.player] = lambda state: state.has(VICTORY, self.player)

    def connect_entrances(self) -> None:
        self.beatable_starts()
        if self.table:
            self.table.roll()
        # Which checks the doors leave a way to, once they lead somewhere.
        self.exclude_unprovable()

    def beaten(self) -> bool:
        """Whether the whole pool beats the seed, each moved door leading
        anywhere it still might."""
        state = self.multiworld.get_all_state(allow_partial_entrances=True)
        return state.has(VICTORY, self.player)

    def settled(self) -> bool:
        """Whether every fill AP makes from here has somewhere to put its
        items."""
        return self.roomy() and self.fits() and rewards.fit(self)

    def roomy(self) -> bool:
        """Whether Link has at least `FREE` starting checks, past those a
        dungeon reward takes first."""
        pocket, givers = rewards.seats(self)
        return len([c for c in self.starting_checks() if c not in pocket + givers]) >= FREE

    def fits(self) -> bool:
        """Whether the checks the whole pool reaches hold every item AP's
        fill keeps off the others, pinned maps and compasses with them."""
        state = self.whole_pool()
        reached = [
            location
            for location in self.get_locations()
            if location.address is not None
            and location.progress_type != LocationProgressType.EXCLUDED
            and location.can_reach(state)
        ]
        kept_in = [i for i in self.multiworld.itempool if i.player == self.player and not i.excludable]
        return len(kept_in) + len(self.get_pre_fill_items()) <= len(reached)

    def whole_pool(self) -> CollectionState:
        """What Link reaches with every item the main fill deals him."""
        state = CollectionState(self.multiworld)
        for item in self.multiworld.itempool:
            if item.player == self.player:
                state.collect(item, True)
        state.sweep_for_advancements(locations=self.get_locations())
        return state

    def starting_checks(self) -> list[Location]:
        """The empty checks Link reaches with only what he starts with, of
        those that may hold an item the seed needs."""
        reached = self.multiworld.get_reachable_locations(CollectionState(self.multiworld), self.player)
        return [
            location
            for location in reached
            if location.address is not None
            and not location.item
            and location.progress_type != LocationProgressType.EXCLUDED
        ]

    def beatable_starts(self) -> None:
        """Starts logic can't beat the seed from, as a child's at the
        Colossus with the songs vanilla, roll again, as the app's do, and
        so do starts too short of checks for AP's fill."""
        for _ in range(spawns.TRIES):
            if not self.setting_values.get(spawns.SHUFFLE) or (self.beaten() and self.settled()):
                return
            self.roll_starts()
        raise OptionError(f"no starts beat the seed in {spawns.TRIES} rolls")

    def roll_starts(self) -> None:
        """Rolls the starts again, and keeps them where the world has both
        their places."""
        table, places = WORLD["spawns"], {r.name for r in self.get_regions()}
        starts = spawns.roll(table, self.random)
        if all(s["place"] in places for s in starts.values()):
            self.starts = starts
            spawns.lead(self, spawns.exits(table, starts, WORLD["opening"], age(self.setting_values)))

    def other_starts(self) -> bool:
        """New starts for ones no door layout beats the seed from, as a
        child's in the desert with the Spirit Temple's door his only way
        out. False when the starts aren't shuffled."""
        if not self.setting_values.get(spawns.SHUFFLE):
            return False
        self.roll_starts()
        self.beatable_starts()
        return True

    def exclude_unprovable(self) -> None:
        """A check our logic doesn't reach with the whole pool in hand gets
        filler, as our fill gives it, and such an event goes. Which checks
        that is depends on the options together, like a shop slot priced past every wallet the
        pool holds, so it's read here rather than from the export."""
        state = self.whole_pool()
        ours = list(self.multiworld.get_locations(self.player))
        origin = self.multiworld.get_region(self.origin_region_name, self.player)
        for location in ours:
            if location.can_reach(state):
                continue
            location.parent_region.locations.remove(location)
            if location.address is None:
                # An event the doors leave no way to, as one with no way in
                # at these options is never made.
                continue
            location.parent_region = origin
            origin.locations.append(location)
            location.access_rule = Location.access_rule
            location.progress_type = LocationProgressType.EXCLUDED

    def fill_slot_data(self) -> dict[str, Any]:
        return {
            "world_version": self.world_version.as_simple_string(),
            "compat": COMPAT,
            "settings": self.setting_values,
        }

    def pre_output(self) -> None:
        """The Way, read here since the outputs are written on threads of
        their own beside AP's playthrough, which takes items out as it goes."""
        values = self.setting_values
        self.way = stones.way(self.multiworld, self.player) if stones.reads_way(values) else []

    def generate_output(self, output_directory: str) -> None:
        names = self.multiworld.player_name
        placements = {
            HASHES[location.name]: placement(location.item, self.player, names)
            for location in self.multiworld.get_locations(self.player)
            if location.address is not None
        }
        seed = {
            "settings": self.setting_values,
            "seed": self.random.getrandbits(64),
            "slot": names[self.player],
            "player": self.player,
            "death_link": bool(self.options.death_link.value),
            # Every slot by number, so the mod can name whoever sends Link
            # an item.
            "players": {player: names[player] for player in self.multiworld.player_ids},
            # The server never sends the start inventory with our
            # items_handling, so the mod hands it over.
            "start": [
                item.code
                for item in self.multiworld.precollected_items[self.player]
                if item.code is not None
            ],
            # What the world rolled, which the app takes instead of rolling.
            "rolls": {"prices": self.prices},
        }
        if self.table:
            seed["rolls"]["doors"] = self.table.pins()
        if self.setting_values.get(spawns.SHUFFLE):
            seed["rolls"]["spawns"] = spawns.pins(self.starts)
        locations = list(self.multiworld.get_locations())
        # The stones speak at every pick but Off.
        if self.setting_values.get(stones.HINTS, "off") != "off":
            seed["hints"] = stones.hints(
                locations, self.player, names, HASHES, self.setting_values, self.way, self.random
            )
        # Each dedicated hint on names where its item waits, in any world.
        asked = [line for id, lines in DEDICATED.items() if self.setting_values.get(id) for line in lines]
        if asked:
            seed["dedicated"] = stones.dedicated(locations, self.player, names, HASHES, asked)
        name = self.multiworld.get_out_file_name_base(self.player)
        ZnxContainer(
            seed,
            placements,
            self.world_version.as_simple_string(),
            COMPAT,
            os.path.join(output_directory, name + ZnxContainer.patch_file_ending),
            player=self.player,
            player_name=names[self.player],
        ).write()
