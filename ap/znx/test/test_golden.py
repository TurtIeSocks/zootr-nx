"""Our logic and the AP world reach the same checks and the same goal:
golden.json holds what Rust reached for each option and item set."""

import unittest
from unittest.mock import patch

from BaseClasses import CollectionState, LocationProgressType

from .. import VICTORY, doors, prices, spawns, split
from ..exported import OPTIONS, WORLD, golden
from ..options import attr
from . import ZnxTestBase, ap_value


class TestGolden(ZnxTestBase):
    def test_golden(self) -> None:
        whole = 0
        for n, case in enumerate(golden()):
            # A case's rows share its settings, so they share its world.
            self.options = {attr(k): ap_value(k, v) for k, v in case["settings"].items()}
            # The world takes the prices, parts, doors and starts the app's
            # seed had, not its own.
            pins = case.get("doors", [])
            with (
                patch.object(prices, "roll", lambda *_: case["prices"]),
                patch.object(split, "parts", lambda *_: case["parts"]),
                patch.object(doors.Doors, "roll", lambda self, *_, **__: self.apply(pins)),
                patch.object(spawns, "roll", lambda table, _: spawns.pinned(table, case["spawns"])),
            ):
                self.world_setup()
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
