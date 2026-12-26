"""A player's own goals: read as the app's `Goal::parse` reads them, asked
at their gate, and refused by name when they're wrong."""

import unittest

from BaseClasses import CollectionState
from Options import OptionError

from ..exported import WORLD
from ..goals import BadGoal, GROUPS, Reader, WORDS, asked, forced, more, words
from ..rules import closure, fold, names
from . import ZnxTestBase

BRIDGE = "bridge-goal"
KEY = "ganons-boss-key-goal"
MEDALLIONS = GROUPS["medallions"]


def read(text: str):
    return Reader(text).whole()[0]


def picked(bridge: str) -> dict:
    """A slot's gates: its own goal at the bridge, Ganon's key at large."""
    return {"rainbow-bridge": "custom", BRIDGE: bridge, "ganons-boss-key": "keys", KEY: "nonsense"}


class TestAGoalReadsAsTheAppReadsIt(unittest.TestCase):
    def test_and_binds_tighter_than_or(self) -> None:
        gohma, morpha, twinrova = (read(f"beat:{boss}") for boss in ("gohma", "morpha", "twinrova"))
        text = "beat:gohma or beat:morpha and beat:twinrova"
        self.assertEqual(read(text), {"any": [gohma, {"all": [morpha, twinrova]}]})
        self.assertEqual(read("(beat:gohma or beat:morpha) and beat:twinrova")["all"][1], twinrova)

    def test_a_group_or_a_list_is_counted(self) -> None:
        self.assertEqual(read("4 of medallions"), {"of": [read(word) for word in MEDALLIONS], "count": 4})
        listed = read("1 of (beat:gohma, 2 of stones)")
        self.assertEqual(listed["of"][1]["count"], 2)

    def test_a_count_past_the_table_asks_more(self) -> None:
        few = read("item:gold-skulltula-token*30")
        many = read("item:gold-skulltula-token*50")
        self.assertEqual(more(few, 20), many)

    def test_past_every_heart_never_holds(self) -> None:
        self.assertIs(read("item:hearts*21"), False)

    def test_a_bad_one_says_what_is_wrong(self) -> None:
        for text, wrong in {
            "": "ends early",
            "item:fake-item": "unknown word `item:fake-item`",
            "beat:gohma*2": "`beat:gohma` takes no count",
            "item:gold-skulltula-token*0": "needs a count above 0",
            "item:gold-skulltula-token*": "needs a count above 0",
            "medallions": "unknown word `medallions`",
            "7 of medallions": "it takes 1 to 6",
            "two of medallions": "`two of` needs a number",
            "2 of fakes": "no group `fakes`",
            "6 of songs": "924 ways",
            "(beat:gohma": r"missing `\)`",
            "beat:gohma beat:morpha": "unexpected `beat:morpha`",
            "beat:gohma and": "ends early",
        }.items():
            with self.subTest(text), self.assertRaisesRegex(BadGoal, wrong):
                read(text)

    def test_too_many_words_are_refused(self) -> None:
        with self.assertRaisesRegex(BadGoal, "words, past the most"):
            read("4 of (3 of songs, 3 of songs, 3 of songs, 3 of songs, 3 of songs)")


class TestOnlyAGateThatWaitsReadsItsGoal(unittest.TestCase):
    def test_the_other_goal_is_left_alone(self) -> None:
        self.assertEqual([goal for goal, _, _ in asked(picked("beat:gohma"))], [BRIDGE])
        self.assertIs(words(picked("beat:gohma"))[KEY], False)

    def test_a_bad_goal_names_its_option(self) -> None:
        with self.assertRaisesRegex(OptionError, "Bridge Goal `item:fake-item`: unknown word"):
            words(picked("item:fake-item"))

    def test_a_token_turns_gold_skulltulas_on(self) -> None:
        self.assertEqual(forced(picked("item:gold-skulltula-token*5")), {"gold-skulltulas": True})
        self.assertEqual(forced(picked("beat:gohma")), {})


class TestSomeOfAreCounted(unittest.TestCase):
    """`{of, count}` folds as its count settles."""

    def test_parts_that_settle_leave_the_rest(self) -> None:
        one, two = ({"items": [name], "count": 1} for name in ("Fake One", "Fake Two"))
        self.assertIs(fold({"of": [True, True, one], "count": 2}, {}), True)
        self.assertIs(fold({"of": [False, True, one], "count": 3}, {}), False)
        self.assertEqual(fold({"of": [True, one, two], "count": 2}, {}), {"any": [one, two]})
        self.assertEqual(fold({"of": [False, one, two], "count": 2}, {}), {"all": [one, two]})
        three = {"of": [one, two, {"any": [one, two]}], "count": 2}
        self.assertEqual(fold(three, {}), three)
        self.assertEqual(names(three), {"Fake One", "Fake Two"})

    def test_every_word_reads(self) -> None:
        for word, row in WORDS.items():
            self.assertTrue(row["rules"], word)
            for tree in row["rules"]:
                self.assertFalse(isinstance(tree, dict) and "goal" in tree, word)


class TestTheBridgeWaitsOnTheGoal(ZnxTestBase):
    options = {
        "rainbow_bridge": "custom",
        "bridge_goal": "item:heart-pieces*3 and 2 of (item:lens-of-truth, item:iron-boots, item:hover-boots)",
    }

    def test_its_items_are_progression_here_alone(self) -> None:
        self.assertTrue(self.world.create_item("Piece of Heart").advancement)

    def test_it_opens_once_met(self) -> None:
        gate = closure(self.world.goal_rules()[BRIDGE], self.player)
        state = CollectionState(self.multiworld)
        for name in ("Piece of Heart", "Piece of Heart", "Lens of Truth", "Iron Boots"):
            state.collect(self.world.create_item(name), True)
            self.assertFalse(gate(state), name)
        state.collect(self.world.create_item("Piece of Heart"), True)
        self.assertTrue(gate(state))


class TestAGoalPastThePoolIsRefused(ZnxTestBase):
    auto_construct = False
    run_default_tests = False
    options = {"rainbow_bridge": "custom", "bridge_goal": "item:heart-pieces*200"}

    def test_refused_by_name(self) -> None:
        with self.assertRaisesRegex(OptionError, "Bridge Goal `item:heart-pieces.200`: .* enough to meet it"):
            self.world_setup()


class TestTheExportLeavesAGoalAtEachGate(unittest.TestCase):
    def test_each_gate_asks_its_own(self) -> None:
        found = set()

        def walk(tree) -> None:
            if isinstance(tree, dict):
                found.update([tree["goal"]] if set(tree) == {"goal"} else [])
                [walk(part) for part in tree.values()]
            elif isinstance(tree, list):
                [walk(part) for part in tree]

        walk({key: WORLD[key] for key in ("checks", "doors", "events", "exits")})
        self.assertEqual(found, {BRIDGE, KEY})
