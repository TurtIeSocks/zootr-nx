"""Our logic and the AP world deal the same pool and reach the same checks
and the same goal: golden.json holds what Rust dealt and reached for each
option and item set."""

import unittest
from collections import Counter
from random import Random
from unittest.mock import patch

from BaseClasses import CollectionState, LocationProgressType
from Options import OptionError

from .. import PROGRESSIVE, VICTORY, ZnxWorld, doors, keys, prices, spawns, split, warps
from ..exported import OPTIONS, TRAP, TURNS, WORLD, golden
from ..options import attr
from ..pool import SIZES, TRADED, USUAL, dealt, lined, roomy
from . import ZnxTestBase, ap_value


def one_ammo(counts: Counter) -> Counter:
    """`counts` with every piece of ammo under one name."""
    out = Counter()
    for item, count in counts.items():
        out["ammo" if item in TURNS["ammo"] else item] += count
    return out


# The cases split into this many tests, so the workers share them.
PARTS = 16


class Golden:
    """Every `PARTS`th case, from the `part`th."""

    run_default_tests = False
    part = 0

    def test_golden(self) -> None:
        whole = 0
        for n, case in list(enumerate(golden()))[self.part :: PARTS]:
            # A case's rows share its settings, so they share its world.
            self.options = {attr(k): ap_value(k, v) for k, v in case["settings"].items()}
            # The world takes the prices, parts, doors, starts, warps and
            # key layouts the app's seed had, not its own, and places
            # nothing more: a row says all Link holds.
            pins, laid = case.get("doors", []), case.get("laid", {})
            if "refused" in case:
                # The options lay a dungeon no pool holds for.
                with (
                    self.subTest(case=n, settings=case["settings"], refused=True),
                    self.assertRaisesRegex(OptionError, case["refused"]),
                ):
                    self.world_setup()
                continue
            with (
                patch.object(prices, "roll", lambda *_: case["prices"]),
                patch.object(split, "parts", lambda *_: case["parts"]),
                patch.object(doors.Doors, "roll", lambda self, *_, **__: self.apply(pins)),
                patch.object(spawns, "roll", lambda table, _: spawns.pinned(table, case["spawns"])),
                patch.object(warps, "roll", lambda _, table, *__: warps.pinned(table, case.get("warps", {}))),
                patch.object(keys, "draw", lambda _, dungeon, __: laid[dungeon]),
                patch.object(ZnxWorld, "pre_fill"),
            ):
                self.world_setup()
            with self.subTest(case=n, settings=case["settings"], laid=True):
                # The options alone say which dungeons lay their keys.
                self.assertEqual(sorted(self.world.lays), sorted(laid))
            with self.subTest(case=n, settings=case["settings"], pool=True):
                self.pool_matches(case)
            for row in case["rows"]:
                with self.subTest(case=n, settings=case["settings"], items=len(row["items"])):
                    state = CollectionState(self.multiworld)
                    for name in row["items"]:
                        state.collect(self.world.create_item(name), True)
                    state.sweep_for_advancements()
                    reached = {
                        location.address
                        for location in self.multiworld.get_reachable_locations(state, self.player)
                        # Our fill gives an excluded check filler: no way in.
                        if location.address is not None and location.progress_type != LocationProgressType.EXCLUDED
                    }
                    self.assertEqual(sorted(reached), row["reachable"])
                    self.assertEqual(state.has(VICTORY, self.player), row["goal"])
                    # The whole pool in hand: what a rule too loose to see
                    # shows only here.
                    whole += row["goal"] and len(row["items"]) == self.world.dealt.total()
        self.assertGreater(whole, 0)

    def pool_matches(self, case: dict) -> None:
        """The last row holds all Rust dealt, before any of it turned to
        traps: which items do is each side's own roll. The souls Link starts
        with for want of room are in neither."""
        values = self.world.setting_values
        rows, started = roomy(self.world.rows(), values[SIZES])
        held_first = [item.name for item in self.multiworld.precollected_items[self.player]]
        self.assertEqual(started, [name for name in held_first if name in started])
        pool = dealt(rows, values, Random(0))
        if values[PROGRESSIVE]:
            pool = lined(pool)
        # A layout's keys lie at its checks: no row holds them.
        total = pool.total()
        pool -= Counter({lay.key: self.world.dealt[lay.key] for lay in self.world.lays.values()})
        want = Counter(case["rows"][-1]["items"])
        rolled = values[TRADED] or any(values[id_] == "ammo" for id_ in USUAL if id_.startswith("filler-"))
        # With no rupee left an added item takes a second piece of some ammo.
        held = sum(row["count"] for row in rows if row["item"] in TURNS["ammo"] and not row.get("added"))
        if rolled or one_ammo(pool)["ammo"] < held:
            # Each side picks the kind itself.
            pool, want = one_ammo(pool), one_ammo(want)
        self.assertEqual(pool, want)
        filled = Counter()
        for row in rows:
            if "source" in row:
                filled[row["source"]] += row["count"]
        self.assertEqual(filled, Counter(case.get("sources", {})))
        self.assertEqual(self.world.dealt[TRAP], case.get("traps", 0))
        checks = [location for location in self.multiworld.get_locations(self.player) if location.address is not None]
        self.assertEqual(len(checks), total)


for part in range(PARTS):
    name = f"TestGolden_{part}"
    globals()[name] = type(name, (Golden, ZnxTestBase), {"part": part})


class TestGoldenCoversWhatItChecks(unittest.TestCase):
    """The cases have to reach what a loose rule would let through: the
    goal both met and not, and every option beside Progressive Items on."""

    def test_the_goal_is_met_and_not(self) -> None:
        goals = {row["goal"] for case in golden() for row in case["rows"]}
        self.assertEqual(goals, {True, False})

    def test_progressive_items_on_beside_each_option(self) -> None:
        cases = golden()
        base = cases[0]["settings"]
        paired = set()
        for case in cases:
            if case["settings"]["progressive-items"] and not base["progressive-items"]:
                paired |= {k for k, v in case["settings"].items() if v != base[k]}
        want = {entry["id"] for entry in OPTIONS if entry["kind"] != "set"} - {"progressive-items"}
        # Only the world's draw reads a price setting: no golden seed varies it.
        want -= set(WORLD["priced"]["settings"])
        self.assertEqual(sorted(want - paired), [])
