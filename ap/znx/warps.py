"""Warp shuffle: where each warp song and each owl lands, rolled as the
app rolls it (`entrances::warps`), from the export's table of warps and its
table of starts."""

from . import spawns


def shuffled(kinds: list, values: dict) -> list:
    """The kinds of warp these options shuffle."""
    return [kind for kind in kinds if values.get(kind["setting"])]


def places(kinds: list, table: dict) -> set[str]:
    """Every place a warp of `kinds` can land."""
    landings = (spawns.pinned(table, landing) for kind in kinds for landing in kind["landings"])
    return {start["place"] for landing in landings for start in landing.values()}


def roll(kinds: list, table: dict, starts: dict, random) -> dict:
    """Where each warp of `kinds` lands, by age, at random: each region is
    as likely as another, then each landing in it, and none shares an area
    with another warp or with `starts`, the ages' own when they rolled. A
    kind with no landing left keeps its vanilla ones."""
    taken = {start["area"] for start in starts.values()}
    out = {}
    for kind in kinds:
        landings = [spawns.pinned(table, landing) for landing in kind["landings"]]
        for warp in kind["warps"]:
            by_region: dict[str, list] = {}
            for landing in landings:
                if landing["child"]["area"] not in taken:
                    by_region.setdefault(landing["child"]["region"], []).append(landing)
            if not by_region:
                break
            out[warp] = random.choice(by_region[random.choice(sorted(by_region))])
            taken.add(out[warp]["child"]["area"])
    return out


def pinned(table: dict, pins: dict) -> dict:
    """The landings `pins` names, as the seed file carries them."""
    owls = {owl: {"child": spawn} for owl, spawn in pins.get("owls", {}).items()}
    return {warp: spawns.pinned(table, to) for warp, to in {**pins.get("songs", {}), **owls}.items()}


def pins(kinds: list, landings: dict) -> dict:
    """Where each rolled warp lands as the seed file carries it."""
    songs, owls = ({w: spawns.pins(landings[w]) for w in kind["warps"] if w in landings} for kind in kinds)
    return {"songs": songs, "owls": {owl: to["child"] for owl, to in owls.items()}}


def exits(kinds: list, landings: dict) -> list:
    """Each warp's exit at each age, to where it rolled, or to its vanilla
    landing. Each is named, as `spawns.exits`' are."""
    out = []
    for kind in kinds:
        for warp, ways in kind["warps"].items():
            for age, way in ways.items():
                # A warp that only counts once it moves has no vanilla one.
                to = landings[warp][age]["place"] if warp in landings else way.get("to")
                if to:
                    out.append({"from": way["from"], "to": to, "rule": way["rule"], "name": f"{warp} as {age}"})
    return out
