"""The doors the world rolls itself, as the app's `entrances` rolls them:
one at a time, each keeping a target only while the whole pool still
beats the seed, OoTR's way.

Each door is left from at each age it has a map for (`leaves`), and Link
lands at each age where another door takes it as its target (`lands`). A
door leads where its target does in the plain game, `EXIT=TARGET`, at
every age both have.

A room's or a grotto's door is its room file's own link until it moves,
so one left where it is keeps those links and joins no pool.

Until it's placed, a door leads to its pool's hub at each age, and a hub
leads to every target no door has taken, so the links grow with the doors
and not with the pairs of them. Placed, it leads to its target alone. An
age's doors, hub and landings are its own, so no age crosses into the
other's maps.

A hub lets a coupled door lead to its own way back, which `group` leaves
out: that only lands Link where he left from, and no layout has it."""

from collections import Counter
from dataclasses import dataclass

from BaseClasses import Entrance, Region

from .exported import WORLD
from .keys import unrolled

DOORS = WORLD["doors"]
DUNGEONS = "shuffle-dungeon-entrances"
OVERWORLD = "shuffle-overworld-entrances"
BOSSES = "shuffle-boss-entrances"
# The kinds of made door, by the word before their way, and what moves each.
MADE = {"interior": "shuffle-interior-entrances", "grotto": "shuffle-grotto-entrances"}
MIXED = "mixed-entrance-pools"
DECOUPLED = "decoupled-entrances"
# Rolls before the generation gives up. With every door in one pool a roll
# takes up to about a second, and one in ten or so finds a layout
# (2026-12-26). They leave time for seven more starts (`START_TRIES`): one
# with no way out, as the desert's, can come up again, and with three more it
# did every time for 2 seeds in 450 that began there (2026-12-27).
TRIES = 200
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
    from where each age leaves it, each target's landings, and the hubs
    between them."""

    def __init__(self, world, regions: dict, layout: Layout) -> None:
        self.world, self.layout = world, layout
        # Where each placed door leads, and the targets they take.
        self.leads: dict[str, str] = {}
        self.taken: set[str] = set()
        self.ways: dict[tuple[str, str], Entrance] = {}
        self.lands: dict[tuple[str, str], Region] = {}
        self.hubs: dict[tuple[str, str], Region] = {}
        # Where a door leads at an age its target has no map for.
        self.nowhere = self.region("nowhere")
        tabled = layout.tabled()
        connect(world, regions, {door: row for door, row in DOORS.items() if door not in tabled})
        for door, row in tabled.items():
            for age, spots in row["leaves"].items():
                copy = self.region(f"{door} ({age})")
                for i, spot in enumerate(spots):
                    if spot["from"] in regions:
                        name = f"{spot['from']} -> {copy.name} {i}"
                        rule = world.rule(world.through(row, age, spot["rule"]))
                        regions[spot["from"]].connect(copy, name, rule)
                self.ways[door, age] = copy.create_exit(f"through {copy.name}")
            for age, spots in row["lands"].items():
                copy = self.lands[door, age] = self.region(f"to {door} ({age})")
                for i, spot in enumerate(spots):
                    if spot["to"] in regions:
                        name = f"{copy.name} -> {spot['to']} {i}"
                        copy.connect(regions[spot["to"]], name, world.rule(spot["rule"]))
        for door in tabled:
            if door in layout.moved:
                self.open(door)
            else:
                self.lead(door, door, False)

    def region(self, name: str) -> Region:
        region = Region(name, self.world.player, self.world.multiworld)
        self.world.multiworld.regions.append(region)
        return region

    def hub(self, door: str, age: str) -> Region:
        """Where `door` leads at `age` until it's placed: to every target of
        its pool that no door has taken."""
        pool = "mixed" if self.layout.mixed else DOORS[door]["kind"]
        if (pool, age) not in self.hubs:
            hub = self.hubs[pool, age] = self.region(f"any {pool} ({age})")
            for target in self.layout.moved:
                if (target, age) in self.lands and (self.layout.mixed or DOORS[target]["kind"] == pool):
                    rule = lambda _, t=target: t not in self.taken
                    hub.connect(self.lands[target, age], f"{hub.name}={target}", rule)
        return self.hubs[pool, age]

    def open(self, door: str) -> None:
        """`door` isn't placed: it leads to its pool's hub."""
        self.taken.discard(self.leads.pop(door, None))
        for age in DOORS[door]["leaves"]:
            self.ways[door, age].connected_region = self.hub(door, age)

    def lead(self, door: str, target: str, coupled: bool) -> None:
        """`door` leads where `target` does, and no other door does.
        Coupled, the way back from `target` leads where `door`'s does."""
        self.leads[door] = target
        self.taken.add(target)
        for age in DOORS[door]["leaves"]:
            self.ways[door, age].connected_region = self.lands.get((target, age), self.nowhere)
        if coupled:
            self.lead(DOORS[target]["pair"], DOORS[door]["pair"], False)

    def beaten(self) -> bool:
        """Whether the whole pool beats the seed through the doors as they
        might lead."""
        return self.world.beaten()

    def roll(self) -> None:
        """Rolls where the moved doors lead, each with its way back when
        coupled, until a layout beats the seed and leaves AP's fills room."""
        random = self.world.random
        # The smallest pools go first: a boss door has the fewest targets
        # to spare, and the sooner it finds none the less the roll cost.
        size = {door: len(self.layout.group(door)) for door in self.layout.moved}
        # A door that found no target goes first next time, before the
        # others take what it needs. The latest leads, or two that only fit
        # one way round could block each other on every roll.
        stuck: list[str] = []
        turned = Counter()
        for tried in range(1, TRIES + 1):
            self.reopen()
            rest = sorted((d for d in self.layout.moved if d not in stuck), key=lambda d: (size[d], random.random()))
            order = stuck + rest
            door = self.place(order)
            if door is None and self.world.settled():
                return self.close()
            turned[None if door else self.world.stranded] += 1
            if door == order[0]:
                # It found no target with every other door open, so no
                # layout beats the seed from these starts.
                self.reopen()
                if not self.world.other_starts():
                    raise RollError(f"no door layout beats the seed: {door} has no target")
            elif tried % START_TRIES == 0:
                # Doors that each find a target when they go first can still
                # take turns blocking each other on every roll.
                self.reopen()
                self.world.other_starts()
            # A layout turned down with no door stuck drops the order, which
            # might lead to its like on every roll.
            stuck = [door, *(d for d in stuck if d != door)] if door else []
        raise RollError(unrolled("door layout", TRIES, turned))

    def reopen(self) -> None:
        """No moved door is placed."""
        for door in self.layout.moved:
            self.open(door)

    def place(self, sources: list[str]) -> str | None:
        """Places `sources` in turn, but for a way back placed with its
        door. The door that found no target, if one didn't."""
        if not self.beaten():
            raise RollError("the seed can't be beaten with every door open")
        coupled = self.layout.coupled
        for door in (d for d in sources if d not in self.leads):
            # Targets landing at more of the ages the door is left at come
            # first: a door that lands nowhere only uses up a target.
            ages = DOORS[door]["leaves"].keys()
            targets = sorted(
                (t for t in self.layout.group(door) if t not in self.taken),
                key=lambda t: (-len(ages & DOORS[t]["lands"].keys()), self.world.random.random()),
            )
            for target in targets:
                self.lead(door, target, coupled)
                if self.beaten():
                    break
                self.open(door)
                if coupled:
                    self.open(DOORS[target]["pair"])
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
        """Every door is placed: takes away the hubs' ways and those that
        land nowhere, and joins each other to where it lands."""
        for hub in self.hubs.values():
            for way in list(hub.exits):
                hub.exits.remove(way)
                way.connected_region.entrances.remove(way)
        for way in self.ways.values():
            if way.connected_region is self.nowhere:
                way.parent_region.exits.remove(way)
            else:
                way.connected_region.entrances.append(way)

    def pins(self) -> list[str]:
        """Where each moved door leads, as `EXIT=TARGET`, ways back too."""
        return [f"{d}={self.leads[d]}" for d in self.layout.moved]


def vanilla(world, regions: dict) -> None:
    """Every door's edges where nothing moves, each named for its door: an
    exit may join the same two places."""
    connect(world, regions, DOORS)


def connect(world, regions: dict, table: dict) -> None:
    """The own edges of each door of `table`."""
    for door, row in table.items():
        # The age that leaves a door from each place.
        ages = {spot["from"]: age for age, spots in row["leaves"].items() for spot in spots}
        for i, edge in enumerate(row["vanilla"]):
            if edge["from"] in regions and edge["to"] in regions:
                name = f"{door} {i}"
                rule = world.rule(world.through(row, ages.get(edge["from"]), edge["rule"]))
                regions[edge["from"]].connect(regions[edge["to"]], name, rule)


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
