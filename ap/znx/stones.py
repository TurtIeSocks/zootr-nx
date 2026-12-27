"""What the gossip stones and the dedicated hints say, picked once every
slot's items are placed. The app words each hint, and gives the entrance
hints their stones from the last items'.
"""

from BaseClasses import CollectionState, ItemClassification, Location, MultiWorld

# The game's gossip stones, one hint each.
STONES = 40

HINTS = "hints"
DISTRIBUTION = "hint-distribution"
CLARITY = "hint-clarity"
BARREN = "barren-hints"
THE_WAY = "the-way"


def way(multiworld: MultiWorld, player: int) -> list[Location]:
    """The Way of the Hero: where the items `player` can't win without wait,
    in any slot's world, earliest sphere first. A check left vanilla counts
    too, by its event, the only kind with an area."""
    left = [location for location in multiworld.get_filled_locations() if location.advancement]
    beaten = multiworld.completion_condition[player]
    found, state = [], CollectionState(multiworld)
    # Nothing found once the goal is in reach is needed for it.
    while not beaten(state) and (sphere := [location for location in left if location.can_reach(state)]):
        for location in sorted(sphere, key=order):
            if location.item.player != player or (location.address is None and not getattr(location, "area", None)):
                continue
            # What the spheres before gave is in reach without it.
            without = state.copy()
            without.sweep_for_advancements([other for other in left if other is not location])
            if not beaten(without):
                found.append(location)
        for location in sphere:
            state.collect(location.item, True, location)
        left = [location for location in left if location not in sphere]
    return found


def reads_way(values: dict) -> bool:
    """Whether the stones read the Way: to name its steps, or for the barren
    areas, which hold none."""
    return values.get(HINTS, "off") != "off" and (values[DISTRIBUTION] == THE_WAY or values[BARREN] > 0)


def order(location: Location) -> tuple[int, str]:
    return location.player, location.name


def skips(multiworld: MultiWorld, player: int, areas: list[str]) -> bool:
    """Whether `player` still wins with nothing the checks of `areas` hold."""
    left = [
        location
        for location in multiworld.get_filled_locations()
        if location.advancement and not (location.player == player and getattr(location, "area", None) in areas)
    ]
    state = CollectionState(multiworld)
    state.sweep_for_advancements(left)
    return multiworld.completion_condition[player](state)


def together(areas: list[str], skips) -> list[str]:
    """The barren areas of `areas` Link can skip together, in their order:
    one he can't skip with those before it is dropped, as in the app.
    Nothing in one is on the Way, but one or two may still hold every copy
    of an item between them, where a seed deals more copies than its rules
    ask."""
    if not areas or skips(areas):
        return areas
    kept: list[str] = []
    for area in areas:
        if skips([*kept, area]):
            kept.append(area)
    return kept


def skipped(multiworld: MultiWorld, player: int, values: dict, needed: list[Location], random) -> list[str]:
    """The barren areas the stones name: none while each names a step of
    the Way."""
    count = 0 if values[DISTRIBUTION] == THE_WAY else values[BARREN]
    locations = list(multiworld.get_locations())
    return barren(locations, player, needed, count, random, lambda areas: skips(multiworld, player, areas))


def barren(locations: list[Location], player: int, needed: list[Location], count: int, random, skips) -> list[str]:
    """Up to `count` areas of `player`'s world with nothing on its Way and no
    other slot's progression item, each once, that `skips` leaves Link
    winning without ([`together`]). An area with more checks is likelier,
    as in the app."""
    ours = [location for location in locations if location.player == player and location.area]
    asked = {
        location.area
        for location in ours
        if location in needed or (location.item.player != player and location.item.advancement)
    }
    weights: dict[str, int] = {}
    for location in ours:
        if location.address is not None and location.area not in asked:
            weights[location.area] = weights.get(location.area, 0) + 1
    out: list[str] = []
    while weights and len(out) < count:
        areas = sorted(weights)
        [area] = random.choices(areas, [weights[area] for area in areas])
        out.append(area)
        del weights[area]
    return together(out, skips)


def hints(
    locations: list[Location],
    player: int,
    names: dict,
    hashes: dict,
    values: dict,
    needed: list[Location],
    skipped: list[str],
    random,
) -> list[dict]:
    """The barren areas `skipped`, then up to one hint for each stone left:
    where this slot's items are, in any slot's world, as Hint Distribution
    picks them. None names a barren area, and no two say the same thing.
    The mod repeats them over the stones when there are fewer."""
    pick = values[DISTRIBUTION]
    found = [
        location
        for location in locations
        if location.address is not None and location.item is not None and location.item.player == player
    ]
    if pick == THE_WAY:
        found = [location for location in needed if location.address is not None]
    elif pick == "needed":
        found = [location for location in found if location.item.advancement]
    else:
        # A trap passes for another item until Link gets it.
        found = [location for location in found if not location.item.classification & ItemClassification.trap]
    if pick != THE_WAY:
        found.sort(key=order)
        random.shuffle(found)
    out, said = [{"barren": area} for area in skipped], set()
    for location in found:
        ours = location.player == player
        if len(out) == STONES or (ours and location.area in skipped):
            continue
        by_area = ours and values[CLARITY] == "area"
        line = (location.item.name, location.player, location.area if by_area else location.name)
        if line not in said:
            said.add(line)
            out.append(hint(location, player, names, hashes))
    return out


def dedicated(locations: list[Location], player: int, names: dict, hashes: dict, asked: list[list[str]]) -> list[dict]:
    """Where this slot's copy of each item a dedicated hint asks for waits,
    in any slot's world: the first by slot and location name, for each line
    `asked` (the names its item may go by)."""
    ours = [
        location
        for location in locations
        if location.address is not None and location.item is not None and location.item.player == player
    ]
    ours.sort(key=order)
    found: list[Location] = []
    for wanted in asked:
        location = next((location for location in ours if location.item.name in wanted), None)
        if location is not None and location not in found:
            found.append(location)
    return [hint(location, player, names, hashes) for location in found]


def hint(location: Location, player: int, names: dict, hashes: dict) -> dict:
    """One stone's hint: our own check by hash, another slot's by name."""
    if location.player == player:
        return {"item": location.item.code, "own": int(hashes[location.name])}
    return {"item": location.item.code, "player": names[location.player], "location": location.name}
