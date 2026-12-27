"""Rule trees as the world reads them with progressive items on."""

import unittest

from .. import kept
from ..rules import fold, held, lined
from . import ZnxTestBase

FAKE = {"Progressive Fake": [["Fake One", "Fake Gift"], ["Fake Two"]]}


def rule(items: list, count: int) -> dict:
    return {"items": items, "count": count}


class TestLined(unittest.TestCase):
    def test_some_levels_read_as_the_lowest(self) -> None:
        both = ["Fake Gift", "Progressive Fake"]
        self.assertEqual(lined(rule(["Fake Two"], 1), FAKE), rule(both, 2))
        self.assertEqual(lined(rule(["Fake One", "Fake Two"], 1), FAKE), rule(both, 1))
        self.assertEqual(lined(rule(["Fake Gift"], 1), FAKE), rule(both, 1))

    def test_others_stay(self) -> None:
        for tree in (rule(["Fake Two", "Fake Other"], 1), rule(["Fake Two"], 2), True):
            self.assertEqual(lined(tree, FAKE), tree)

    def test_under_all_and_any(self) -> None:
        tree = {"all": [{"any": [rule(["Fake Two"], 1), False]}]}
        want = {"all": [{"any": [rule(["Fake Gift", "Progressive Fake"], 2), False]}]}
        self.assertEqual(lined(tree, FAKE), want)

    def test_longshot_is_the_second_hookshot(self) -> None:
        every = kept(lambda level: True)
        self.assertEqual(lined(rule(["Longshot"], 1), every), rule(["Progressive Hookshot"], 2))


class TestHeld(unittest.TestCase):
    def test_a_number_holds_its_own_value(self) -> None:
        settings = {"fake-price": 40}
        self.assertTrue(held("fake-price=40", settings))
        self.assertFalse(held("fake-price=400", settings))


class TestOnce(unittest.TestCase):
    """A rule many places hold is read once a world."""

    shared = {"any": [{"setting": "fake"}, rule(["Fake One"], 1)]}

    def test_a_shared_rule_is_read_once(self) -> None:
        both = fold({"all": [self.shared, {"all": [self.shared, rule(["Fake Two"], 1)]}]}, {"fake": False}, {})
        self.assertIs(both["all"][0], both["all"][1]["all"][0])

    def test_other_settings_read_it_anew(self) -> None:
        self.assertEqual(fold(self.shared, {"fake": False}), rule(["Fake One"], 1))
        self.assertIs(fold(self.shared, {"fake": True}), True)


class TestNutBagLine(ZnxTestBase):
    """With progressive items on, the Nut Bag (30) is the line's first
    level. The pool deals one upgrade as the line, from the scrub that
    sells it."""

    run_default_tests = False
    options = {"progressive_items": True, "scrubs": "all"}
    level = 1
    dealt = 1

    def test_the_30_bag_is_its_level_of_the_line(self) -> None:
        world = self.multiworld.worlds[self.player]
        tree = lined(rule(["Deku Nut Bag (30)"], 1), world.levels)
        self.assertEqual(tree["count"], self.level)
        self.assertEqual(world.pool()["Progressive Deku Nut Bag"], self.dealt)
        self.assertNotIn("Deku Nut Bag (20)", world.pool())


class TestNutBagLineShuffled(TestNutBagLine):
    """The shuffle puts the (20) first: the (30) is the second, and the
    pool deals the (20) as the line too."""

    options = {"progressive_items": True, "scrubs": "all", "shuffle_nut_bag": True}
    level = 2
    dealt = 2

