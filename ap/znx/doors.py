"""The doors the world rolls itself, as the app's `entrances` rolls them:
one at a time, each keeping a target only while the whole pool still
beats the seed, OoTR's way.

Each door is left from at each age it has a map for (`leaves`), and Link
lands at each age where another door takes it as its target (`lands`). A
door leads where its target does in the plain game, `EXIT=TARGET`, at
every age both have.

A room's or a grotto's door is its room file's own link until it moves,
so one left where it is keeps those links and joins no pool.

Every door might lead to every target its group has until it's placed:
a way from the door to each target, open while the target is still one
it might take. Link lands at an age only where that age's copy of a door
that leads there is reached, so no age crosses into the other's maps."""

from dataclasses import dataclass

from BaseClasses import Entrance, Region

from .exported import WORLD

DOORS = WORLD["doors"]
DUNGEONS = "shuffle-dungeon-entrances"
OVERWORLD = "shuffle-overworld-entrances"
BOSSES = "shuffle-boss-entrances"
# The kinds of made door, by the word before their way, and what moves each.
MADE = {"interior": "shuffle-interior-entrances", "grotto": "shuffle-grotto-entrances"}
MIXED = "mixed-entrance-pools"
DECOUPLED = "decoupled-entrances"
# Rolls before the generation gives up. One takes about 50 ms, and with
# a closed forest about one in twelve finds a layout (2026-12-08).
TRIES = 100
# Rolls from the same starts before new ones are rolled. Of 434 seeds from
# the desert, those that rolled took 15 at most (2026-12-26).
START_TRIES = 25


class RollError(Exception):
    pass


def made(row: dict) -> str | None:
    """The setting that moves `row`'s door, when it's a room's or a
    grotto's."""
    return MADE.get(row["kind"].partition("-")[0])


@dataclass(frozen=True)
class Layout:
    """The doors the options move, by id, and how: every kind in one pool
    when mixed, each door with its way back when coupled."""

    moved: tuple[str, ...] = ()
    mixed: bool = False
    coupled: bool = True

    @classmethod
    def of(cls, values: dict) -> "Layout":
        pick = values.get(DUNGEONS, "off")

        def moves(row: dict) -> bool:
            if row["kind"] == "overworld":
                return bool(values.get(OVERWORLD))
            if row["kind"].startswith("boss-"):
                return values.get(BOSSES) == "on"
            if setting := made(row):
                return bool(values.get(setting))
            return pick == "on-ganon" or pick == "on" and not row["ganon"]

        moved = tuple(door for door, row in DOORS.items() if moves(row))
        return cls(moved, bool(values.get(MIXED)), not values.get(DECOUPLED))

    def tabled(self) -> dict[str, dict]:
        """The doors the table places, once any moves: each but a made one
        left where it is, which keeps its own links."""
        moved = set(self.moved)
        return {door: row for door, row in DOORS.items() if door in moved or not made(row)}

    def group(self, door: str) -> list[str]:
        """What `door` might lead to: a door of its own kind's target (a
        dungeon's front for a door into one, a boss's room for a boss door, a
        grotto for a grotto's hole), or any moved door's when mixed. Coupled,
        never its own way back's, which would land Link beside the door he
        left by, unless pools are split by direction."""
        if door not in self.moved:
            return [door]
        kind = DOORS[door]["kind"]
        same = [t for t in self.moved if self.mixed or DOORS[t]["kind"] == kind]
        loops = self.coupled and (self.mixed or kind == "overworld")
        return [t for t in same if not loops or t != DOORS[door]["pair"]]


class Doors:
    """The door table's regions in one world: each door's copies, entered
    from where each age leaves it, its ways to the targets it might take,
    and each target's landings."""

    def __init__(self, world, regions: dict, layout: Layout) -> None:
        self.world, self.layout = world, layout
        self.leave: dict[tuple[str, str], Region] = {}
        # The doors that might still lead to each target, and those placed.
        tabled = layout.tabled()
        connect(world, regions, {door: row for door, row in DOORS.items() if door not in tabled})
        self.might: dict[str, set[str]] = {t: set() for t in tabled}
        self.led: set[str] = set()
        self.ways: dict[tuple[str, str], Entrance] = {}
        lands: dict[tuple[str, str], Entrance] = {}
        for door, row in tabled.items():
            here, there = self.region(door), self.region(f"to {door}")
            for age, spots in row["leaves"].items():
                copy = self.region(f"{door} ({age})")
                for i, spot in enumerate(spots):
                    if spot["from"] in regions:
                        name = f"{spot['from']} -> {copy.name} {i}"
                        regions[spot["from"]].connect(copy, name, world.rule(spot["rule"]))
                copy.connect(here)
                self.leave[door, age] = copy
            for age, spots in row["lands"].items():
                copy = self.region(f"to {door} ({age})")
                for i, spot in enumerate(spots):
                    if spot["to"] in regions:
                        name = f"{copy.name} -> {spot['to']} {i}"
                        copy.connect(regions[spot["to"]], name, world.rule(spot["rule"]))
                rule = lambda state, t=door, age=age: self.reached(state, t, age)
                lands[door, age] = there.connect(copy, rule=rule)
        for door in tabled:
            for target in layout.group(door):
                self.might[target].add(door)
                rule = lambda _, d=door, t=target: d in self.might[t]
                self.ways[door, target] = self.region(door).connect(
                    self.world.multiworld.get_region(f"to {target}", world.player), f"{door}={target}", rule
                )
                for age in DOORS[target]["lands"]:
                    if (door, age) in self.leave:
                        world.multiworld.register_indirect_condition(self.leave[door, age], lands[target, age])

    def region(self, name: str) -> Region:
        multiworld = self.world.multiworld
        if name in multiworld.regions.region_cache[self.world.player]:
            return multiworld.get_region(name, self.world.player)
        region = Region(name, self.world.player, multiworld)
        multiworld.regions.append(region)
        return region

    def reached(self, state, target: str, age: str) -> bool:
        """Whether Link lands at `target` at `age`: that age's copy of a
        door that might lead there is reached."""
        return any((d, age) in self.leave and self.leave[d, age].can_reach(state) for d in self.might[target])

    def lead(self, door: str, target: str, coupled: bool) -> None:
        """`door` leads where `target` does, and no other door does.
        Coupled, the way back from `target` leads where `door`'s does."""
        for t in self.might:
            self.might[t].discard(door)
        self.might[target] = {door}
        self.led.add(door)
        if coupled:
            self.lead(DOORS[target]["pair"], DOORS[door]["pair"], False)

    def beaten(self) -> bool:
        """Whether the whole pool beats the seed through the doors as they
        might lead."""
        return self.world.beaten()

    def roll(self) -> None:
        """Rolls where the moved doors lead, each with its way back when
        coupled, until a layout beats the seed and leaves AP's fills room."""
        random, start = self.world.random, {t: set(ds) for t, ds in self.might.items()}
        # A door that found no target goes first next time, before the
        # others take what it needs. The latest leads, or two that only fit
        # one way round could block each other on every roll.
        stuck: list[str] = []
        for tried in range(1, TRIES + 1):
            self.reopen(start)
            rest = sorted((d for d in self.layout.moved if d not in stuck), key=lambda _: random.random())
            order = stuck + rest
            door = self.place(order)
            if door is None and self.world.settled():
                return self.close()
            if door == order[0]:
                # It found no target with every other door open, so no
                # layout beats the seed from these starts.
                self.reopen(start)
                if not self.world.other_starts():
                    raise RollError(f"no door layout beats the seed: {door} has no target")
            elif tried % START_TRIES == 0:
                # Doors that each find a target when they go first can still
                # take turns blocking each other on every roll.
                self.reopen(start)
                self.world.other_starts()
            # A layout turned down with no door stuck drops the order, which
            # might lead to its like on every roll.
            stuck = [door, *(d for d in stuck if d != door)] if door else []
        raise RollError(f"no door layout beat the seed in {TRIES} rolls")

    def reopen(self, might: dict[str, set[str]]) -> None:
        """Every door might lead where `might` says, and none is placed."""
        self.might, self.led = {t: set(ds) for t, ds in might.items()}, set()

    def place(self, sources: list[str]) -> str | None:
        """Places `sources` in turn, but for a way back placed with its
        door. The door that found no target, if one didn't."""
        if not self.beaten():
            raise RollError("the seed can't be beaten with every door open")
        coupled = self.layout.coupled
        for door in (d for d in sources if d not in self.led):
            # Targets landing at more of the ages the door is left at come
            # first: a door that lands nowhere only uses up a target.
            ages = DOORS[door]["leaves"].keys()
            targets = sorted(
                (t for t, ds in self.might.items() if door in ds),
                key=lambda t: (-len(ages & DOORS[t]["lands"].keys()), self.world.random.random()),
            )
            for target in targets:
                was = {t: set(ds) for t, ds in self.might.items()}, set(self.led)
                self.lead(door, target, coupled)
                if self.beaten():
                    break
                self.might, self.led = was
            else:
                return door
        return None

    def apply(self, pins: list[str]) -> None:
        """The doors lead where `pins` say, as `EXIT=TARGET`, each door's
        way back with it when coupled."""
        for pin in pins:
            self.lead(*pin.split("=", 1), self.layout.coupled)
        self.close()

    def close(self) -> None:
        """Takes away every way a door no longer might take."""
        for (door, target), way in self.ways.items():
            if door not in self.might[target]:
                way.parent_region.exits.remove(way)
                way.connected_region.entrances.remove(way)
        self.ways = {k: w for k, w in self.ways.items() if k[0] in self.might[k[1]]}

    def pins(self) -> list[str]:
        """Where each moved door leads, as `EXIT=TARGET`, ways back too."""
        leads = {door: target for target, ds in self.might.items() for door in ds}
        return [f"{d}={leads[d]}" for d in self.layout.moved]


def vanilla(world, regions: dict) -> None:
    """Every door's edges where nothing moves, each named for its door: an
    exit may join the same two places."""
    connect(world, regions, DOORS)


def connect(world, regions: dict, table: dict) -> None:
    """The own edges of each door of `table`."""
    for door, row in table.items():
        for i, edge in enumerate(row["vanilla"]):
            if edge["from"] in regions and edge["to"] in regions:
                name = f"{door} {i}"
                regions[edge["from"]].connect(regions[edge["to"]], name, world.rule(edge["rule"]))


def ways(layout: Layout) -> list[dict]:
    """The ways the doors might lead, as exits, rules aside: each door to
    each target it might take, at each age both have. Where nothing moves,
    each door's own edges. What a door might lead to only keeps a place in
    the world."""
    out = [edge for row in DOORS.values() for edge in row["vanilla"]]
    if not layout.moved:
        return out
    for door, row in layout.tabled().items():
        for age, spots in row["leaves"].items():
            for target in layout.group(door):
                lands = DOORS[target]["lands"].get(age, [])
                out.extend({"from": s["from"], "to": spot["to"]} for s in spots for spot in lands)
    return out
