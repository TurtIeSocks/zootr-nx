"""Spawn shuffle: where each age starts, rolled as the app rolls it, from
the export's table of starts. Each region is as likely as another, then
each start in it, and the adult's lands in an area the child's doesn't."""

SHUFFLE = "shuffle-spawns"
# How many times a world rolls the starts before it gives up.
TRIES = 100


def roll(table: dict, random) -> dict:
    """Each age's start, at random."""

    def pick(age: str, not_area: str | None = None) -> dict:
        by_region: dict[str, list] = {}
        for start in table["starts"]:
            if start["age"] == age and start["area"] != not_area:
                by_region.setdefault(start["region"], []).append(start)
        return random.choice(by_region[random.choice(sorted(by_region))])

    child = pick("child")
    return {"child": child, "adult": pick("adult", child["area"])}


def pinned(table: dict, pins: dict) -> dict:
    """The starts `pins` names, as the seed file carries them."""
    by_spawn = {(s["age"], s["spawn"]): s for s in table["starts"]}
    return {age: by_spawn[(age, spawn)] for age, spawn in pins.items()}


def vanilla(table: dict) -> dict:
    """Each age's vanilla start."""
    return pinned(table, table["vanilla"])


def exits(table: dict, starts: dict, opening: str, age: str) -> list:
    """The opening's exit to the starting age's start, and Return to
    Start's from anywhere to each age's. Each is named, since another exit
    may join the same two places (a warp song to the same spot)."""
    out = [{"from": opening, "to": starts[age]["place"], "rule": True, "name": f"wake as {age}"}]
    for a, s in starts.items():
        out.append({"from": table["hubs"][a], "to": s["place"], "rule": True, "name": f"return to {a} start"})
    return out


def lead(world, exits_: list) -> None:
    """Points each of `exits_` (as [`exits`] names them) where it says, but
    one these options leave out."""
    made = {entrance.name: entrance for entrance in world.get_entrances()}
    for exit_ in exits_:
        if entrance := made.get(exit_["name"]):
            entrance.connected_region.entrances.remove(entrance)
            entrance.connect(world.get_region(exit_["to"]))


def pins(starts: dict) -> dict:
    """Each age's start as the seed file carries it."""
    return {age: start["spawn"] for age, start in starts.items()}
