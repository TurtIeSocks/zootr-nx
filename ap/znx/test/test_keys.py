"""The rows that keep keys in their own dungeon: each pinned copy lands
inside, and a dungeon the counting rules leave too little room in lays
its small keys by one of the export's layouts. And the spare keys, one
more than locks in two temples."""

import unittest
from collections import Counter
from itertools import count
from unittest.mock import patch

from BaseClasses import CollectionState
from Fill import FillError, distribute_planned_blocks, parse_planned_blocks, resolve_early_locations_for_planned
from Options import OptionError

from .. import ZnxLocation, ZnxWorld, doors, rewards, spawns
from ..exported import WORLD
from ..keys import INSIDE, LAYOUTS, PINS, met, room, stripped, unrolled
from . import ZnxTestBase, ap_value

SINGLES = {"keys_own_dungeon": True, "keys": ap_value("keys", "singles")}
RINGS = {"keys_own_dungeon": True, "keys": ap_value("keys", "rings")}
BOSSES = {"boss_keys_own_dungeon": True, "boss_keys": ap_value("boss-keys", "shuffled")}
SPARE = {"spare_small_keys": True}
# Each temple with a spare, and how many keys it then deals one at a time.
SPARED = {"Water Temple Small Key": 5, "Spirit Temple Small Key": 6}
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

    # The copies a dungeon deals past its layout's.
    spare: Counter = Counter()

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
                self.assertEqual(at, [lay.key] * (self.world.dealt[lay.key] - self.spare[lay.key]))


class TestSmallKeysInside(KeysInside, ZnxTestBase):
    options = SINGLES

    def test_the_water_temple_lays_its_keys(self) -> None:
        self.assertIn(WATER, self.world.lays)


class TestKeyRingsInside(KeysInside, ZnxTestBase):
    options = RINGS

    def test_the_water_temple_lays_its_ring(self) -> None:
        self.assertEqual(self.world.lays[WATER].key, "Water Temple Key Ring")


class TestASpareKeyInside(KeysInside, ZnxTestBase):
    """A spare is a key past the layout's: it waits with the pinned copies
    and lands at any check of its dungeon."""

    options = {**SINGLES, **SPARE}
    spare = Counter(dict.fromkeys(SPARED, 1))

    def test_the_two_temples_deal_a_key_more_than_locks(self) -> None:
        self.assertEqual({key: self.world.dealt[key] for key in SPARED}, SPARED)
        self.assertEqual(self.world.dealt["Forest Temple Small Key"], 5)

    def test_the_water_temple_still_lays_four(self) -> None:
        self.assertEqual(len(self.world.lays[WATER].layout["checks"]), 4)


class TestASpareKeyAnywhere(ZnxTestBase):
    options = {"keys": ap_value("keys", "singles"), **SPARE}

    def test_the_two_temples_deal_a_key_more_than_locks(self) -> None:
        self.assertEqual({key: self.world.dealt[key] for key in SPARED}, SPARED)


class TestASpareKeyByTheRoll(ZnxTestBase):
    """Under Rings or Keysanity a temple that rolls its keys one at a time
    deals the spare, and one that rolls a ring deals the ring alone."""

    options = {"keys": ap_value("keys", "mixed"), **SPARE}

    def test_a_temple_deals_its_ring_or_its_keys_and_a_spare(self) -> None:
        for key, copies in SPARED.items():
            with self.subTest(key):
                ring = key.replace("Small Key", "Key Ring")
                dealt = (self.world.dealt[key], self.world.dealt[ring])
                self.assertIn(dealt, {(copies, 0), (0, 1)})


class TestNoSpareOnKeyRings(ZnxTestBase):
    options = {"keys": ap_value("keys", "rings"), **SPARE}

    def test_no_temple_deals_a_small_key(self) -> None:
        self.assertEqual({key: self.world.dealt[key] for key in SPARED}, dict.fromkeys(SPARED, 0))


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
    """A boss key that goes with its dungeon's small keys stays inside with
    them: on a temple's ring, or a copy of its own beside single keys."""

    options = {**SINGLES, "keys": ap_value("keys", "mixed"), "boss_keys": ap_value("boss-keys", "rings")}

    def world_setup(self, *args, **kwargs) -> None:
        # Mixed rolls each dungeon: the first seed with a temple of each.
        for seed in count():
            super().world_setup(seed)
            if len(set(self.temples().values())) == 2:
                return

    def temples(self) -> dict[str, str]:
        """How each temple's small keys come."""
        forms = {self.world.pinned[name]: PINS[name]["form"] for name in self.world.pinned if "form" in PINS[name]}
        return {at: form for at, form in forms.items() if "Temple" in at and f"{at} Boss Key" in PINS}

    def test_a_boss_key_is_kept_inside_beside_single_keys(self) -> None:
        for dungeon, form in self.temples().items():
            with self.subTest(dungeon, form=form):
                self.assertEqual(f"{dungeon} Boss Key" in self.world.pinned, form == "singles")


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


class TestAPlannedKeyIsRefused(ZnxTestBase):
    """A key plando sets is one more than the seed deals where a row keeps
    its dungeon's keys inside: the world names it and the dungeon."""

    auto_construct = False
    run_default_tests = False

    def planned(self, options: dict, item: str, dungeon: str | None, **block) -> None:
        """A world of `options` with plando's `item` at a check in `dungeon`
        no layout has, its plando run where AP runs it."""
        check = next(c for c in INSIDE[dungeon] if "when" not in c and c["name"] not in LAIN)
        self.options = {**options, "plando_items": [{"item": item, "location": check["name"], **block}]}

        def plando(world) -> None:
            multiworld = world.multiworld
            multiworld.plando_item_blocks = parse_planned_blocks(multiworld)
            resolve_early_locations_for_planned(multiworld)
            distribute_planned_blocks(multiworld, multiworld.plando_item_blocks[world.player])

        with patch.object(ZnxWorld, "generate_basic", plando):
            self.world_setup()

    def test_each_kept_key_is_refused_by_name(self) -> None:
        for options, item, dungeon, at in (
            (SINGLES, "Water Temple Small Key", WATER, None),
            (SINGLES, "Water Temple Small Key", WATER, WATER),
            (RINGS, "Water Temple Key Ring", WATER, None),
            # The form this world doesn't deal, and a dungeon it doesn't lay.
            (RINGS, "Water Temple Small Key", WATER, None),
            (SINGLES, "Forest Temple Small Key", "Forest Temple", None),
            (BOSSES, "Forest Temple Boss Key", "Forest Temple", None),
        ):
            for block in ({}, {"from_pool": False}):
                with self.subTest(item, at=at, **block):
                    with self.assertRaisesRegex(OptionError, f"^{item}: .* {dungeon}'s keys inside"):
                        self.planned(options, item, at, **block)

    def test_a_key_plando_finds_no_place_for_is_refused(self) -> None:
        # AP puts one it couldn't place in the pool.
        with patch.object(ZnxLocation, "can_fill", return_value=False):
            with self.assertRaisesRegex(OptionError, "^Water Temple Small Key: "):
                self.planned(SINGLES, "Water Temple Small Key", None)

    def test_what_no_row_keeps_is_planned(self) -> None:
        for options, item in ((SINGLES, "Hookshot"), (BOSSES, "Water Temple Small Key")):
            with self.subTest(item):
                self.planned({"keys": ap_value("keys", "singles"), **options}, item, None)
                placed = [spot.item.name for spot in self.multiworld.get_filled_locations()]
                self.assertIn(item, placed)


class TestNoLayoutFits(ZnxTestBase):
    """With a check of every layout excluded, the world says which dungeon
    has nowhere to lay its keys."""

    auto_construct = False
    run_default_tests = False
    options = {**SINGLES, "exclude_locations": LAIN}

    def test_the_error_names_the_dungeon(self) -> None:
        with self.assertRaisesRegex(OptionError, WATER):
            self.world_setup()


class TestAFailedFillSaysWhatHadNoRoom(ZnxTestBase):
    auto_construct = False
    run_default_tests = False

    def test_the_error_names_what_was_filled(self) -> None:
        for options, error in (
            (BOSSES, "Temple: no room inside for the keys"),
            ({"maps_compasses": "own_dungeon"}, ": no room inside for its map and compass"),
            ({"maps_compasses": "any_dungeon"}, "^Maps and Compasses: the dungeons have no room"),
            ({"maps_compasses": "overworld"}, "^Maps and Compasses: the overworld has no room"),
        ):
            full = patch(f"{ZnxWorld.__module__}.fill_restrictive", side_effect=FillError("full"))
            with self.subTest(**options), full:
                self.options = options
                with self.assertRaisesRegex(OptionError, error) as raised:
                    self.world_setup()
                self.assertNotIn("None", str(raised.exception))


class TestAKeyNoRollReachesIsNamed(ZnxTestBase):
    """Where what turns each roll down is a laid key out of reach, the
    error says so, and names its dungeon."""

    auto_construct = False
    run_default_tests = False

    def rolls(self, options: dict, error: type[Exception], lost: str) -> None:
        """Each roll of `options` beats the seed, with every key out of
        reach: the first dungeon laid is named."""
        self.options = {**SINGLES, **options}
        yes, nothing = lambda _: True, lambda world: CollectionState(world.multiworld)
        with (
            patch.multiple(ZnxWorld, beaten=yes, roomy=yes, fits=yes, whole_pool=nothing),
            patch.object(rewards, "fit", return_value=True),
            patch.object(spawns, "TRIES", 3),
            patch.object(doors, "TRIES", 3),
            self.assertRaisesRegex(error, f"^Fire Temple: no {lost} left a way to each key kept inside it in 3 rolls"),
        ):
            self.world_setup()

    def test_by_the_starts(self) -> None:
        self.rolls({"shuffle_spawns": True}, OptionError, "starts")

    def test_by_the_doors(self) -> None:
        self.rolls({"shuffle_dungeon_entrances": "on"}, doors.RollError, "door layout")

    def test_most_rolls_say_why(self) -> None:
        self.assertEqual(unrolled("starts", 3, Counter({None: 2, WATER: 1})), "no starts beat the seed in 3 rolls")


DECOUPLED = {
    "shuffle_dungeon_entrances": "on_ganon",
    "shuffle_overworld_entrances": True,
    "shuffle_boss_entrances": "on",
    "shuffle_interior_entrances": True,
    "shuffle_grotto_entrances": True,
    "mixed_entrance_pools": True,
    "decoupled_entrances": True,
}


class TestKeysInsideDecoupledDoors(KeysInside, ZnxTestBase):
    """Decoupled doors can leave a dungeon no way in, and its keys stay
    inside it: the world keeps doors that leave each a check to wait at."""

    options = {**SINGLES, **BOSSES, **DECOUPLED}

    def test_a_roll_with_no_room_inside_rolls_again(self) -> None:
        real, asked = ZnxWorld.housed, []

        def housed(world) -> bool:
            """No room in the first two rolls, then what the roll leaves."""
            asked.append(world)
            return len(asked) > 2 and real(world)

        with patch.object(ZnxWorld, "housed", housed):
            self.world_setup()
        self.assertGreater(len(asked), 2)

    def test_a_dungeon_with_no_check_in_reach_has_no_room(self) -> None:
        dungeon = next(iter(self.world.pinned.values()))
        keys = [item for item in self.world.pre_fill_items if self.world.pinned.get(item.name) == dungeon]
        held = [location for location in self.multiworld.get_locations(self.player) if location.item in keys]
        self.assertEqual(len(held), len(keys))
        # As before `pre_fill`: the keys wait and their checks are empty.
        for location in held:
            location.item.location, location.item, location.locked = None, None, False
        self.assertTrue(self.world.housed())
        self.assertFalse([item.name for item in keys if item.location])
        with patch.object(ZnxLocation, "can_reach", lambda location, state: location.dungeon != dungeon):
            self.assertFalse(self.world.housed())
        self.assertEqual(self.world.stranded, dungeon)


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
