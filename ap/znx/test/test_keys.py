"""The rows that keep keys in their own dungeon: each pinned copy lands
inside, and a dungeon the counting rules leave too little room in lays
its small keys by one of the export's layouts."""

import unittest
from collections import Counter

from Options import OptionError

from ..exported import WORLD
from ..keys import INSIDE, LAYOUTS, PINS, met, room, stripped
from . import ZnxTestBase, ap_value

SINGLES = {"keys_own_dungeon": True, "keys": ap_value("keys", "singles")}
RINGS = {"keys_own_dungeon": True, "keys": ap_value("keys", "rings")}
BOSSES = {"boss_keys_own_dungeon": True, "boss_keys": ap_value("boss-keys", "shuffled")}
WATER = "Water Temple"
# The Water Temple's layouts with each key apart, and every check any has.
POOL = LAYOUTS["dungeons"][WATER]["singles"]
LAIN = sorted({name for layout in POOL for name in layout["checks"]})

KEYS = frozenset({"Water Temple Small Key", "Water Temple Key Ring"})
HOOK = {"items": ["Hookshot"], "count": 1}
THREE = {"items": ["Water Temple Key Ring", "Water Temple Small Key"], "count": 3}


class TestRoom(unittest.TestCase):
    def test_a_key_waits_where_fewer_are_asked(self) -> None:
        # Two spots that ask none hold the first two, and a third key
        # needs a spot that asks two or fewer.
        self.assertEqual(room([2, 0, 0]), 2)
        self.assertEqual(room([2, 0, 1]), 3)
        self.assertEqual(room([0, 5]), 0)
        self.assertEqual(room([]), 0)


class TestKeyCounts(unittest.TestCase):
    def test_met_counts_the_keys_alone(self) -> None:
        tree = {"all": [HOOK, THREE]}
        self.assertFalse(met(tree, KEYS, 2))
        self.assertTrue(met(tree, KEYS, 3))
        self.assertTrue(met({"any": [THREE, HOOK]}, KEYS, 0))

    def test_stripped_meets_each_count_of_the_keys(self) -> None:
        self.assertEqual(stripped({"all": [HOOK, {"any": [THREE, HOOK]}]}, KEYS), {"all": [HOOK, {"any": [True, HOOK]}]})
        self.assertIs(stripped(THREE, KEYS), True)


class TestTheExportLaysKeys(unittest.TestCase):
    def test_a_layout_names_its_dungeons_checks_and_places(self) -> None:
        for dungeon, table in LAYOUTS["dungeons"].items():
            inside = {check["name"] for check in INSIDE[dungeon]}
            for form in ("singles", "rings"):
                for n, layout in enumerate(table.get(form, [])):
                    with self.subTest(dungeon=dungeon, form=form, layout=n):
                        self.assertLessEqual(set(layout["checks"]), inside)
                        self.assertLessEqual(set(layout["parts"]), set(table["places"]))

    def test_each_edge_of_a_boss_door_leaves_at_an_age(self) -> None:
        # A layout's door rule is an age's: each own edge of the door has one.
        for door, row in WORLD["doors"].items():
            if "dungeon" in row:
                leaves = {spot["from"] for spots in row["leaves"].values() for spot in spots}
                self.assertLessEqual({edge["from"] for edge in row["vanilla"]}, leaves, door)

    def test_every_small_key_has_both_forms(self) -> None:
        forms = Counter((pin["dungeon"], pin["form"]) for pin in PINS.values() if "form" in pin)
        self.assertEqual(set(forms.values()), {1})
        self.assertEqual({form for _, form in forms}, {"singles", "rings"})


class KeysInside:
    """Every copy the options pin waits inside its dungeon before the main
    fill, and off its pool. Each class of options takes these tests with
    the base's."""

    def test_each_copy_inside_its_dungeon(self) -> None:
        pinned = self.world.pinned
        self.assertTrue(pinned)
        held = Counter()
        for location in self.multiworld.get_locations(self.player):
            item = location.item
            if item and item.player == self.player and item.name in pinned:
                with self.subTest(location.name):
                    self.assertEqual(location.dungeon, pinned[item.name])
                held[item.name] += 1
        self.assertEqual(held, Counter({name: self.world.dealt[name] for name in pinned}))
        self.assertFalse([item.name for item in self.multiworld.itempool if item.name in pinned])

    def test_a_layout_holds_its_keys(self) -> None:
        for dungeon, lay in self.world.lays.items():
            with self.subTest(dungeon):
                at = [self.world.get_location(name).item.name for name in lay.layout["checks"]]
                self.assertEqual(at, [lay.key] * self.world.dealt[lay.key])


class TestSmallKeysInside(KeysInside, ZnxTestBase):
    options = SINGLES

    def test_the_water_temple_lays_its_keys(self) -> None:
        self.assertIn(WATER, self.world.lays)


class TestKeyRingsInside(KeysInside, ZnxTestBase):
    options = RINGS

    def test_the_water_temple_lays_its_ring(self) -> None:
        self.assertEqual(self.world.lays[WATER].key, "Water Temple Key Ring")


class TestMixedKeysInside(KeysInside, ZnxTestBase):
    options = {**SINGLES, "keys": ap_value("keys", "mixed")}


class TestBossKeysInside(KeysInside, ZnxTestBase):
    options = BOSSES

    def test_no_small_key_is_pinned(self) -> None:
        self.assertFalse([name for name in self.world.pinned if "form" in PINS[name]])
        self.assertFalse(self.world.lays)


class TestBothRows(KeysInside, ZnxTestBase):
    options = {**SINGLES, **BOSSES}


class TestBossKeysOnTheRingsInside(KeysInside, ZnxTestBase):
    """A boss key that goes with its dungeon's ring stays in with it."""

    options = {**RINGS, "boss_keys": ap_value("boss-keys", "rings")}


class TestTheRowsOffPinNothing(ZnxTestBase):
    run_default_tests = False
    options = {"keys": ap_value("keys", "singles"), "boss_keys": ap_value("boss-keys", "shuffled")}

    def test_no_copy_is_pinned(self) -> None:
        self.assertEqual((self.world.pinned, self.world.lays), ({}, {}))
        self.assertFalse(self.world.get_pre_fill_items())


class TestALayoutSkipsAnExcludedCheck(ZnxTestBase):
    run_default_tests = False
    # A check some of the layouts have a key at, and not all.
    SOME = next((name for name in LAIN if not all(name in layout["checks"] for layout in POOL)), None)
    options = {**SINGLES, "exclude_locations": [SOME] if SOME else []}

    def test_no_key_lies_there(self) -> None:
        if not self.SOME:
            self.skipTest("every layout has the same checks")
        for seed in range(4):
            self.world_setup(seed)
            self.assertNotIn(self.SOME, self.world.lays[WATER].layout["checks"])


class TestALayoutSkipsAPlannedCheck(TestALayoutSkipsAnExcludedCheck):
    SOME = TestALayoutSkipsAnExcludedCheck.SOME
    options = {**SINGLES, "plando_items": [{"item": "Deku Nuts (5)", "location": SOME}] if SOME else []}


class TestNoLayoutFits(ZnxTestBase):
    """With a check of every layout excluded, the world says which dungeon
    has nowhere to lay its keys."""

    auto_construct = False
    run_default_tests = False
    options = {**SINGLES, "exclude_locations": LAIN}

    def test_the_error_names_the_dungeon(self) -> None:
        with self.assertRaisesRegex(OptionError, WATER):
            self.world_setup()


class TestTheChildsHookshotIsRefused(ZnxTestBase):
    """The Water Temple's pools count no key a child spends, and he spends
    them with the Hookshot: the world names the dungeon and the option."""

    auto_construct = False
    run_default_tests = False
    options = {**SINGLES, "both_ages": ap_value("both-ages", ["both-ages-hookshot"])}

    def test_the_error_names_the_dungeon_and_the_option(self) -> None:
        with self.assertRaisesRegex(OptionError, f"{WATER}: .* Both Ages: Hookshot off"):
            self.world_setup()


class TestShortcutsLayTheShadowTemple(KeysInside, ZnxTestBase):
    """With the shortcuts open the Shadow Temple's keys take a layout too,
    from the pool drawn with them open."""

    options = {**SINGLES, "dungeon_shortcuts": True}

    def test_the_shadow_temple_lays_its_keys(self) -> None:
        self.assertIn("Shadow Temple", self.world.lays)
