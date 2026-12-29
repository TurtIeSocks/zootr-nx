"""Ocarina of Time (znx): the Switch 2 remake through zootr-nx.

The world only evaluates what `zootr ap export` wrote to `data/`: the
places, exits and checks of our logic, the pool and the options.
"""

import os
from collections import Counter
from typing import Any

from BaseClasses import CollectionState, Item, ItemClassification, Location, LocationProgressType, Region, Tutorial
from Fill import FillError, fill_restrictive
from Options import OptionError
from worlds.AutoWorld import WebWorld, World

from . import doors, goals, hunt, keys, pool, prices, rewards, rules, spawns, split, stones, warps
from .exported import (
    CLASSES,
    COMPAT,
    DEDICATED,
    HASHES,
    ITEM_NAME_TO_ID,
    LEVELS,
    LINES,
    LOCATION_NAME_TO_ID,
    OPTIONS,
    POOL,
    SHARES,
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
            setting, pick = word_of(word)
            out[setting] = pick or True
    return {**out, **goals.forced(out)}


def waited(values: dict) -> dict:
    """`values` with each picked option that waits on others (its `waits`)
    put back to what it plays as until one of them is picked, as the app
    does (`settings::with_picks`): boss keys go on the key rings only where
    small keys come as rings. Each option is read as those before it play,
    so one that waits itself meets nothing."""
    out = dict(values)
    for entry in OPTIONS:
        picked = next((o for o in entry.get("options", []) if o["id"] == values.get(entry["id"])), {})
        waits = picked.get("waits")
        if waits and not any(out.get(setting) == pick for setting, pick in map(word_of, waits["on"])):
            out[entry["id"]] = waits["plays"]
    return out


def word_of(word: str) -> tuple[str, str]:
    """`keys=anywhere` as its setting and its pick."""
    setting, _, pick = word.partition("=")
    return setting, pick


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

# What the fill finds no room for, by the pick that pins it.
SHORT = {
    "own-dungeon": "no room inside for its map and compass",
    "any-dungeon": "Maps and Compasses: the dungeons have no room for them all",
    "overworld": "Maps and Compasses: the overworld has no room for them all",
}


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
    # Every rule read so far, folded, lined and closed (`rules.once`).
    folds: dict
    lines: dict
    closures: dict
    # The rule of each goal the player wrote, by its option, and every item
    # they ask for: progression in this slot alone.
    goals: dict
    asked: frozenset = frozenset()
    # The door table's regions, with any door moved.
    table: "doors.Doors | None" = None
    # Each age's start, from the export's spawn table.
    starts: dict
    # Where each warp song and owl that rolled lands, by age.
    landings: dict
    # Where the items it can't win without wait, when the stones read it.
    way: list[Location]
    barren: list[str]
    # The dungeon of each key copy the options keep inside, by its name.
    pinned: dict[str, str]
    # Each dungeon whose small keys lie by a layout, and each by its
    # places before the boss door.
    lays: dict[str, keys.Lay]
    parts: dict[str, keys.Lay]
    # The dungeon with a key kept inside out of reach, where that's what
    # turned the last roll of the starts or the doors down.
    stranded: str | None = None
    # Each reward's seat, as the last roll that asked dealt them.
    dealt_rewards: list = []

    def generate_early(self) -> None:
        values = {}
        for entry in OPTIONS:
            values.update(setting_values(entry, getattr(self.options, attr(entry["id"]))))
        # What a pick forces, before the roll and after: an adult roll opens
        # the door and the forest, a child roll nothing.
        self.setting_values = waited(forced(rolled(forced(values), self.random)))
        hunt.check(self.setting_values)
        self.prices = prices.roll(self.setting_values, self.random)
        self.goals = goals.words(self.setting_values)
        self.words = {**self.setting_values, **prices.words(self.prices), **self.goals}
        self.folds, self.lines, self.closures = {}, {}, {}
        self.starts, self.landings = self.drawn_starts()
        self.levels = kept(self.holds)
        share = SHARES[self.setting_values.get(ICE_TRAPS, "off")]
        rows, started = pool.roomy(self.rows(), self.setting_values[pool.SIZES])
        deal = pool.dealt(rows, self.setting_values, self.random)
        # By a level's own name and by its line's: traps come before the line.
        wants = [*self.goal_rules().values(), *(self.fold(goal) for goal in self.goals.values())]
        self.asked = frozenset().union(*map(rules.names, wants))
        self.dealt = pool.trapped(deal, share, self.random, self.asked)
        if self.setting_values[PROGRESSIVE]:
            self.dealt = pool.lined(self.dealt)
        self.pinned = keys.pinned(self)
        # Both inventories take either mode's names: logic reads this one's.
        for option in (self.options.start_inventory, self.options.start_inventory_from_pool):
            spelled_items = spelled(option.value, self.holds, bool(self.setting_values[PROGRESSIVE]))
            option.value.clear()
            option.value.update(spelled_items)
        for item in started:
            self.multiworld.push_precollected(self.create_item(item))

    def drawn_starts(self) -> tuple[dict, dict]:
        """Each age's start, then where the warps land, each rolled where
        its option is on, or vanilla."""
        table, rolls = WORLD["spawns"], self.setting_values.get(spawns.SHUFFLE)
        starts = spawns.roll(table, self.random) if rolls else spawns.vanilla(table)
        kinds = warps.shuffled(WORLD["warps"], self.setting_values)
        return starts, warps.roll(kinds, table, starts if rolls else {}, self.random)

    def start_exits(self) -> list:
        """The exits to each age's start, and the warps'."""
        opening = spawns.exits(WORLD["spawns"], self.starts, WORLD["opening"], age(self.setting_values))
        return opening + warps.exits(WORLD["warps"], self.landings)

    def rows(self) -> list:
        """The pool's rows, each with its count under these options."""
        return pool.counted(POOL, self.holds, self.setting_values)

    def holds(self, row: dict) -> bool:
        """Whether these options hold `row`: a check, event, pool row or
        line's level an option adds or takes away carries `when`."""
        return "when" not in row or self.fold(row["when"]) is True

    def fold(self, tree):
        """`tree` with what these options say of it settled."""
        return rules.fold(tree, self.words, self.folds)

    def read(self, tree):
        """`tree` under these options, its levels as this mode names them."""
        tree = self.fold(tree)
        return rules.lined(tree, self.levels, self.lines) if self.setting_values[PROGRESSIVE] else tree

    def rule(self, tree) -> rules.Rule | None:
        tree = self.read(tree)
        return None if tree is True else rules.closure(tree, self.player, self.closures)

    def goal_rules(self) -> dict:
        """The rule of each goal the player wrote, by its option."""
        return {goal: self.read(tree) for goal, tree in self.goals.items()}

    def check_goals(self) -> None:
        """Refuses a goal of the player's own that every item and event of
        the seed together can't meet, as one past what the pool deals."""
        state = self.holding()
        for location in self.get_locations():
            # An event, or a small key where its layout has it.
            if location.item:
                state.collect(location.item, True)
        for goal, _, _ in goals.asked(self.setting_values):
            if not rules.closure(self.goal_rules()[goal], self.player)(state):
                text = self.setting_values[goal]
                raise OptionError(f"{goals.LABELS[goal]} `{text}`: this seed doesn't deal enough to meet it")

    def live_places(self, exits: list) -> set[str]:
        """The places the options' exits lead to from the start, or from
        anywhere a start or a warp might yet roll. The world holds every
        place some option opens, like the dead Deku Tree under Adult Deku
        Tree, and the rest have no way in."""
        ways: dict[str, set[str]] = {}
        for exit_ in exits:
            ways.setdefault(exit_["from"], set()).add(exit_["to"])
        live = {self.origin_region_name, *self.might_roll()}
        todo = list(live)
        while todo:
            new = ways.get(todo.pop(), set()) - live
            live |= new
            todo += new
        return live

    def might_roll(self) -> set[str]:
        """Every place a roll of the starts and the warps can pick."""
        table = WORLD["spawns"]
        out = {s["place"] for s in table["starts"]} if self.setting_values.get(spawns.SHUFFLE) else set()
        return out | warps.places(warps.shuffled(WORLD["warps"], self.setting_values), table)

    def create_regions(self) -> None:
        open_ = lambda e: self.fold(e.get("rule", True)) is not False
        exits = list(filter(open_, WORLD["exits"] + self.start_exits()))
        layout = doors.Layout.of(self.setting_values)
        regions = {name: Region(name, self.player, self.multiworld) for name in WORLD["places"]}
        live = self.live_places(exits + list(filter(open_, doors.ways(layout))))
        regions = {name: region for name, region in regions.items() if name in live}
        self.multiworld.regions.extend(regions.values())
        self.lays = keys.lays(self, regions)
        self.parts = {place: lay for lay in self.lays.values() for place in lay.places}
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
            at = self.spots(self.laid(check["at"]), regions)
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
            at = self.spots(self.laid(event["at"]), regions)
            if event["at"] and not at:
                # No way in with these options: never reached, not free.
                continue
            location = self.place(event["name"], None, at, regions, origin)
            location.area = event.get("area")
            location.place_locked_item(ZnxItem(event["name"], ItemClassification.progression, None, self.player))
        for lay in self.lays.values():
            for name in lay.layout["checks"]:
                self.get_location(name).place_locked_item(self.create_item(lay.key))

    def laid(self, at: list) -> list:
        """`at` as the layout of its dungeon has it, where the world lays
        one: its rule there for the counting rules' keys."""
        lay = next((self.parts[spot["place"]] for spot in at if spot["place"] in self.parts), None)
        return lay.at(self, at) if lay else at

    def through(self, row: dict, age: str | None, tree):
        """A door's rule from `age`'s side: the boss door of a dungeon the
        world lays asks its layout's keys."""
        lay = self.lays.get(row.get("dungeon"))
        return lay.door(self, age, tree) if lay else tree

    def spots(self, at: list, regions: dict) -> list:
        """The spots of `at` these options leave a way into."""
        return [
            spot
            for spot in at
            if spot["place"] in regions and self.fold(spot["rule"]) is not False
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
        class_ = "progression" if name in self.asked else CLASSES[name]
        return ZnxItem(name, ItemClassification[class_], ITEM_NAME_TO_ID[name], self.player)

    def pool(self) -> Counter:
        """The items these options deal, as the app's deal counts them."""
        return self.dealt

    def create_items(self) -> None:
        # A copy a pick pins to a region waits for `pre_fill`, off the pool
        # the main fill deals: a key kept inside its dungeon, and a map or
        # compass under the maps-compasses pick. A layout has its keys, and
        # a spare past them waits with the pinned.
        pinned = self.setting_values.get(MAPS) in LANDS
        lain = Counter({lay.key: len(lay.layout["checks"]) for lay in self.lays.values()})
        self.pre_fill_items = []
        for item, count in self.pool().items():
            made = [self.create_item(item) for _ in range(count - lain[item])]
            if item in self.pinned or (pinned and item in COPIES):
                self.pre_fill_items += made
            else:
                self.multiworld.itempool += made

    def get_pre_fill_items(self) -> list[Item]:
        # An item link's group world never creates items.
        return getattr(self, "pre_fill_items", [])

    def pre_fill(self) -> None:
        """The dungeon rewards where their picks put them, then each pinned
        copy at a check its pick lets it land at: a dungeon's keys inside
        it, then the maps and compasses, Own Dungeon a dungeon at a time
        and the others all at once. `KEPT` starting checks, any of them,
        stay open for the main fill."""
        keys.unplanned(self)
        rewards.place(self)
        groups = self.pins()
        if not groups:
            return
        starting = self.starting_checks()
        kept = self.random.sample(starting, min(KEPT, len(starting)))
        for (filler, pick, dungeon), items in groups.items():
            try:
                self.pin((filler, pick, dungeon), items, kept)
            except FillError as error:
                short = SHORT[pick] if filler else "no room inside for the keys these options keep there"
                raise OptionError(f"{dungeon}: {short}" if dungeon else short) from error

    def pins(self) -> dict[tuple[bool, str, str | None], list[Item]]:
        """The copies `pre_fill` has yet to place, by what they are (a map
        or compass, or a key), the pick that pins them and its dungeon."""
        maps = self.setting_values.get(MAPS)
        groups: dict[tuple[bool, str, str | None], list[Item]] = {}
        for item in self.pre_fill_items:
            if item.location:
                continue
            if item.name in self.pinned:
                group = (False, "own-dungeon", self.pinned[item.name])
            else:
                group = (True, maps, COPIES[item.name] if maps == "own-dungeon" else None)
            groups.setdefault(group, []).append(item)
        # Keys first, by their dungeon: logic needs them where Link gets in.
        return dict(sorted(groups.items(), key=lambda group: group[0][0]))

    def pin(self, group: tuple[bool, str, str | None], items: list[Item], kept: list[Location]) -> None:
        """Places `items` at checks `group`'s pick lets them land at, off
        `kept`, each where Link reaches it with the rest in hand."""
        filler, pick, dungeon = group
        spots = [
            location
            for location in self.multiworld.get_unfilled_locations(self.player)
            if location.address is not None and location not in kept and LANDS[pick](dungeon, location.dungeon)
        ]
        self.random.shuffle(spots)
        fill_restrictive(
            self.multiworld,
            self.without(items),
            spots,
            items,
            single_player_placement=True,
            lock=True,
            # A key never waits at a check that takes only filler.
            allow_excluded=filler,
        )
        if items:
            # AP only warns of what it left over where the seed is beaten
            # without it.
            raise FillError(f"no check takes {', '.join(sorted({item.name for item in items}))}")

    def get_filler_item_name(self) -> str:
        # One our deal has too. An item link's group world has no options
        # set: every row, with every add that gives more.
        counts = self.pool() if hasattr(self, "dealt") else pool.every()
        filler = Counter({item: n for item, n in counts.items() if CLASSES[item] == "filler"})
        return filler.most_common(1)[0][0]

    def set_rules(self) -> None:
        self.multiworld.completion_condition[self.player] = lambda state: state.has(VICTORY, self.player)

    def connect_entrances(self) -> None:
        self.check_goals()
        self.beatable_starts()
        if self.table:
            self.table.roll()
        # Which checks the doors leave a way to, once they lead somewhere.
        self.exclude_unprovable()
        self.open_early()

    def beaten(self) -> bool:
        """Whether the whole pool beats the seed, each moved door leading
        anywhere it still might. The door roll asks hundreds of times, so
        it sweeps this slot alone, and stops at the win."""
        state = self.holding()
        left = [location for location in self.get_locations() if location.advancement]
        while not state.has(VICTORY, self.player):
            reached = [location for location in left if location.can_reach(state)]
            if not reached:
                return False
            for location in reached:
                state.collect(location.item, True, location)
            left = [location for location in left if location not in state.locations_checked]
        return True

    def holding(self) -> CollectionState:
        """A state with every item this slot deals."""
        state = CollectionState(self.multiworld)
        ours = [item for item in self.multiworld.itempool if item.player == self.player]
        for item in ours + self.get_pre_fill_items():
            state.collect(item, True)
        return state

    def settled(self) -> bool:
        """Whether every fill AP makes from here has somewhere to put its
        items."""
        self.stranded = None
        return self.roomy() and self.fits() and rewards.fit(self) and self.keyed() and self.housed()

    def keyed(self) -> bool:
        """Whether the whole pool reaches each small key a layout has. The
        app lays one only at a check its seed reaches, and rolls new doors
        where a dungeon has too few: a pool's layout comes as it is."""
        if not self.lays:
            return True
        state = self.whole_pool()
        for dungeon, lay in self.lays.items():
            if not all(self.get_location(name).can_reach(state) for name in lay.layout["checks"]):
                self.stranded = dungeon
                return False
        return True

    def housed(self) -> bool:
        """Whether each key `pre_fill` keeps in its dungeon finds a check
        there behind the doors as they lead: placed as `pre_fill` will, and
        taken back. Doors can leave a dungeon no way in, or one age's
        alone, and the app rolls new ones there too."""
        for group, items in self.pins().items():
            if group[0]:
                continue
            try:
                self.pin(group, list(items), [])
                fits = True
            except FillError:
                fits = False
            for item in items:
                if item.location:
                    item.location.item, item.location.locked = None, False
                    item.location = None
            if not fits:
                self.stranded = group[2]
                return False
        return True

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
            and not location.item
            and location.progress_type != LocationProgressType.EXCLUDED
            and location.can_reach(state)
        ]
        kept_in = [i for i in self.multiworld.itempool if i.player == self.player and not i.excludable]
        return len(kept_in) + len(self.get_pre_fill_items()) <= len(reached)

    def whole_pool(self) -> CollectionState:
        """What Link reaches with every item this slot deals."""
        return self.without([])

    def without(self, items: list[Item]) -> CollectionState:
        """What Link reaches with every item of his still to place but
        `items`, and what each check already holds."""
        state = CollectionState(self.multiworld)
        ours = [item for item in self.multiworld.itempool if item.player == self.player]
        waiting = [item for item in self.get_pre_fill_items() if not item.location and item not in items]
        for item in ours + waiting:
            state.collect(item, True)
        state.sweep_for_advancements(locations=self.get_locations())
        return state

    def starting_checks(self, *held: Item) -> list[Location]:
        """The empty checks Link reaches with only what he starts with,
        `held` and the events those open, of those that may hold an item the
        seed needs."""
        state = CollectionState(self.multiworld)
        for item in held:
            state.collect(item, True)
        state.sweep_for_advancements(locations=self.get_locations())
        reached = self.multiworld.get_reachable_locations(state, self.player)
        return [
            location
            for location in reached
            if location.address is not None
            and not location.item
            and location.progress_type != LocationProgressType.EXCLUDED
        ]

    def open_early(self) -> None:
        """With fewer than `FREE` starting checks, as a child's behind a
        closed forest and locked doors, AP's fill places one item that opens
        more before the rest. It fills those checks last, and may be left
        with nothing that leads on: 82 seeds in 302 were (2026-12-28)."""
        opened = len(self.starting_checks())
        if opened >= FREE:
            return
        ours = {item.name: item for item in self.multiworld.itempool if item.player == self.player and item.advancement}
        openers = [name for name, item in ours.items() if len(self.starting_checks(item)) > opened]
        if openers:
            self.multiworld.early_items[self.player][self.random.choice(openers)] = 1

    def beatable_starts(self) -> None:
        """Starts logic can't beat the seed from, as a child's at the
        Colossus with the songs vanilla, roll again, as the app's do, and
        so do starts too short of checks for AP's fill. Where the warps
        land rolls with them."""
        if not self.shuffles_starts():
            return
        turned = Counter()
        for _ in range(spawns.TRIES):
            beaten = self.beaten()
            if beaten and self.settled():
                return
            turned[self.stranded if beaten else None] += 1
            self.roll_starts()
        raise OptionError(keys.unrolled("starts", spawns.TRIES, turned))

    def shuffles_starts(self) -> bool:
        """Whether a start or a warp's landing rolls."""
        return bool(self.setting_values.get(spawns.SHUFFLE) or self.landings)

    def roll_starts(self) -> None:
        """Rolls the starts and landings again."""
        self.starts, self.landings = self.drawn_starts()
        spawns.lead(self, self.start_exits())

    def other_starts(self) -> bool:
        """New starts for ones no door layout beats the seed from, as a
        child's in the desert with the Spirit Temple's door his only way
        out. False when nothing about them is shuffled."""
        if not self.shuffles_starts():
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
            if location.address is not None and location.item:
                # Its layout has a small key here, which is no filler.
                raise OptionError(f"{location.dungeon}: these options leave no way to its small key at {location.name}")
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
        """The Way and the barren areas, read here since the outputs are
        written on threads of their own beside AP's playthrough, which takes
        items out as it goes."""
        values, reads = self.setting_values, stones.reads_way(self.setting_values)
        self.way = stones.way(self.multiworld, self.player) if reads else []
        self.barren = stones.skipped(self.multiworld, self.player, values, self.way, self.random) if reads else []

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
        if warps.shuffled(WORLD["warps"], self.setting_values):
            seed["rolls"]["warps"] = warps.pins(WORLD["warps"], self.landings)
        locations = list(self.multiworld.get_locations())
        # The stones speak at every pick but Off.
        if self.setting_values.get(stones.HINTS, "off") != "off":
            seed["hints"] = stones.hints(
                locations, self.player, names, HASHES, self.setting_values, self.way, self.barren, self.random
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
