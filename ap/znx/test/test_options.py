"""AP's default tests (every location reachable with everything, the
goal set, a fill that completes) for each option's other values."""

import json
import os
import unittest
from collections import Counter
from hashlib import sha256
from itertools import product

from BaseClasses import LocationProgressType
from Options import OptionError
from .. import COPIES, FREE, KEPT, LANDS, rolled
from ..exported import OPTIONS, TRAP, WORLD, golden
from ..options import ZnxOptions, attr, setting_values
from . import ZnxTestBase, ap_value


def other_values(entry: dict) -> list:
    if entry["kind"] == "toggle":
        return [not entry["default"]]
    if entry["kind"] == "number":
        return [n for n in (entry["min"], entry["max"]) if n != entry["default"]]
    if entry["kind"] == "goal":
        # Read only while its gate waits on it: `test_goals` runs each.
        return []
    return [ap_value(entry["id"], option["id"]) for option in entry["options"] if option["id"] != entry["default"]]


def drawn(world) -> str:
    """A digest of all a fill reads of `world`: its regions' ways, its
    checks and events, what each asks for, and its pool."""
    trees = {id(rule): tree for tree, rule in world.closures.values()}
    ask = lambda spot: trees.get(id(spot.access_rule), True)
    leads = lambda way: way.connected_region and way.connected_region.name
    ways = [[w.parent_region.name, w.name, leads(w), ask(w)] for w in world.get_entrances()]
    spots = [[s.parent_region.name, s.name, s.progress_type, s.item and s.item.name, ask(s)] for s in world.get_locations()]
    pool = [[item.name, item.classification] for item in world.multiworld.itempool + world.get_pre_fill_items()]
    return sha256(json.dumps([ways, spots, pool]).encode()).hexdigest()


class OptionTest(ZnxTestBase):
    """An option's world, built from one seed to see whether it's one these
    tests have run: more than half the options, as a skipped cutscene,
    leave the world as it is. Only a new one takes AP's default tests, from
    a seed of its own."""

    ran: dict[str, str] = {}

    def setUp(self) -> None:
        self.world_setup(0)

    def test_defaults(self) -> None:
        name = type(self).__name__
        first = self.ran.setdefault(drawn(self.world), name)
        if first != name:
            self.skipTest(f"the world of {first}")
        self.world_setup()
        super().test_defaults()


for entry in OPTIONS:
    for value in other_values(entry):
        name = f"Test_{attr(entry['id'])}_{value}"
        globals()[name] = type(name, (OptionTest,), {"options": {attr(entry["id"]): value}})

# The options that change the checks or the pool together (`ap::JOINT`,
# which the export writes as each option's `joint` group): Met Zelda keeps
# Zelda's Letter ✅ out with NPC Gifts, Freed has no check for the
# membership card, Cows lose their milk to the bottle cap, and Progressive
# Items names a line's levels by what the starter bag and Magic Meter
# options keep.
JOINT = {}
for entry in OPTIONS:
    if "joint" in entry:
        JOINT.setdefault(entry["joint"], []).append(entry)


def combos(entries: list) -> list:
    """The combinations of `entries`' values to build a world with: the
    ones golden's cases hold, which the export cuts to every pair of
    values, or with ZNX_ALL_COMBOS set (every run but a PR's) every one.
    Not its mixes of every option, whose combinations are chance."""
    if os.environ.get("ZNX_ALL_COMBOS"):
        return list(product(*([ap_value(e["id"], e["default"]), *other_values(e)] for e in entries)))
    alone = [case["settings"] for case in golden() if "mixed" not in case]
    held = {tuple(json.dumps(settings[e["id"]]) for e in entries) for settings in alone}
    return [tuple(ap_value(e["id"], json.loads(v)) for e, v in zip(entries, c)) for c in sorted(held)]


for group, entries in sorted(JOINT.items()):
    for combo in combos(entries):
        options = {attr(e["id"]): value for e, value in zip(entries, combo)}
        name = f"Test_joint_{group}_" + "_".join(str(value) for value in combo)
        globals()[name] = type(name, (OptionTest,), {"options": options})


class TestTheExportNamesItsJointGroups(unittest.TestCase):
    """The groups come from the export, not a list kept here: each one
    combines at least two options, over every value of each."""

    def test_groups(self) -> None:
        self.assertGreaterEqual(len(JOINT), 2)
        for entries in JOINT.values():
            self.assertGreaterEqual(len(entries), 2)
            self.assertTrue(all(e["kind"] in ("toggle", "choice") for e in entries))


class TestANumberedChoiceTakesItsNumber(unittest.TestCase):
    """YAML gives `shop_slots: 4` as the int 4, which AP reads as a value."""

    def test_the_number_is_the_option(self) -> None:
        for entry in OPTIONS:
            if entry["id"] != "shop-slots":
                continue
            option = ZnxOptions.type_hints[attr(entry["id"])]
            for o in entry["options"]:
                given = int(o["id"]) if o["id"].isdigit() else o["name"]
                picked = option.from_any(given)
                self.assertEqual(setting_values(entry, picked), {entry["id"]: o["id"]})


class TestDeadTreeOnlyWithAdultDekuTree(ZnxTestBase):
    """A place only an option opens is a region only with that option."""

    def test_no_way_in_no_region(self) -> None:
        names = {region.name for region in self.multiworld.get_regions(self.player)}
        self.assertNotIn("deku-tree-adult", names)
        self.assertIn("deku-tree-child", names)


class TestDeadTreeWithAdultDekuTree(ZnxTestBase):
    options = {"adult_deku_tree": True}

    def test_a_way_in_a_region(self) -> None:
        names = {region.name for region in self.multiworld.get_regions(self.player)}
        self.assertIn("deku-tree-adult", names)


class TestEventWithNoWayInIsNotFree(ZnxTestBase):
    """An event whose every spot these options close is never reached,
    rather than given at the start."""

    EVENT = {"name": "Beat FakeBoss", "at": [{"place": WORLD["opening"], "rule": False}]}

    def setUp(self) -> None:
        WORLD["events"].append(self.EVENT)
        self.addCleanup(WORLD["events"].remove, self.EVENT)
        super().setUp()

    def test_not_placed(self) -> None:
        names = {location.name for location in self.multiworld.get_locations(self.player)}
        self.assertNotIn(self.EVENT["name"], names)


RACE = "GV Running Man Race"


class TestRaceGiftFollowsTheCarpenters(ZnxTestBase):
    """Freeing the carpenters in play opens the race, so it's a check without Freed too."""

    options = {"running_race": True}

    def test_a_check_without_freed(self) -> None:
        location = self.multiworld.get_location(RACE, self.player)
        self.assertNotEqual(location.progress_type, LocationProgressType.EXCLUDED)


class TestRaceGiftWithFreed(ZnxTestBase):
    options = {"running_race": True, "gerudo_fortress": "freed"}

    def test_a_check_with_freed(self) -> None:
        location = self.multiworld.get_location(RACE, self.player)
        self.assertNotEqual(location.progress_type, LocationProgressType.EXCLUDED)



class TestProgressiveItemsOffDealsEachLevel(ZnxTestBase):
    """Off, each line's copies go by its levels' own names, lowest first."""

    options = {"progressive_items": False, "npc_gifts": True}

    def test_each_level_once(self) -> None:
        pool = self.multiworld.worlds[self.player].pool()
        self.assertNotIn("Progressive Hookshot", pool)
        self.assertEqual((pool["Hookshot"], pool["Longshot"]), (1, 1))
        self.assertEqual((pool["Adult's Wallet"], pool["Giant's Wallet"]), (1, 1))


class TestProgressiveItemsOnDealsTheLine(ZnxTestBase):
    options = {"progressive_items": True}

    def test_the_line_s_name(self) -> None:
        pool = self.multiworld.worlds[self.player].pool()
        self.assertEqual(pool["Progressive Hookshot"], 2)
        self.assertNotIn("Longshot", pool)


class TestStartInventoryFromPoolOffInTheLineSpelling(ZnxTestBase):
    """Off, a line's name counts as its first levels, so logic reads them."""

    options = {
        "progressive_items": False,
        "start_inventory_from_pool": {"Progressive Slingshot": 1, "Progressive Hookshot": 2, "Magic Bean": 1},
    }

    def test_the_levels_are_what_starts(self) -> None:
        start = self.multiworld.worlds[self.player].options.start_inventory_from_pool.value
        self.assertEqual(start, {"Fairy Slingshot": 1, "Hookshot": 1, "Longshot": 1, "Magic Bean": 1})


class TestStartInventoryFromPoolOnInTheLevelSpelling(ZnxTestBase):
    """On, a level's name counts as the line's copies up to it, and the
    higher level of two named holds the lower."""

    options = {
        "progressive_items": True,
        "start_inventory_from_pool": {"Hookshot": 1, "Longshot": 1, "Fairy Slingshot": 1, "Magic Bean": 1},
        "start_inventory": {"Big Bomb Bag": 1},
    }

    def test_the_line_s_copies_are_what_starts(self) -> None:
        options = self.multiworld.worlds[self.player].options
        self.assertEqual(
            options.start_inventory_from_pool.value,
            {"Progressive Hookshot": 2, "Progressive Slingshot": 1, "Magic Bean": 1},
        )
        self.assertEqual(options.start_inventory.value, {"Progressive Bomb Bag": 2})


class TestATricksPlacesGoByTheirNames(ZnxTestBase):
    """Two places listed, the trick itself off: those two on, the rest off."""

    picked = ["Shadow Temple", "Bottom of the Well"]
    options = {"trick_no_lens": False, "no_lens_of_truth_in": picked}

    def test_listed_on_rest_off(self) -> None:
        values = self.world.setting_values
        places = next(e for e in OPTIONS if e["id"] == "no-lens-of-truth-in")["options"]
        self.assertEqual([o["label"] for o in places if values[o["id"]]], self.picked)
        self.assertFalse(values["trick-no-lens"])


class TestFortressKeysMixedIsRolled(ZnxTestBase):
    """The world rolls Mixed to Rings or Keysanity, and the slot's
    settings carry the roll, never Mixed."""

    options = {"gerudo_fortress": "normal", "fortress_keys": "mixed"}

    def test_rolled(self) -> None:
        values = self.multiworld.worlds[self.player].setting_values
        self.assertIn(values["fortress-keys"], ("rings", "singles"))


class TestStartingAgeRandom(ZnxTestBase):
    """The world rolls Random to Child or Adult, and the slot's settings
    carry the roll. Random forces nothing itself: an adult roll opens the
    door and the forest, as Adult does, and a child roll leaves them."""

    options = {"starting_age": "roll"}

    def test_rolled_with_its_forces(self) -> None:
        values = self.world.setting_values
        self.assertIn(values["starting-age"], ("child", "adult"))
        options = next(e["options"] for e in OPTIONS if e["id"] == "starting-age")
        random = next(o for o in options if o["id"] == "random")
        self.assertFalse(random.get("forces"))
        adult = next(o for o in options if o["id"] == "adult")
        self.assertTrue(adult["forces"])
        for word in adult["forces"]:
            setting, _, value = word.partition("=")
            if values["starting-age"] == "adult":
                self.assertEqual(values[setting], value or True, word)
            else:
                self.assertNotEqual(values.get(setting), value or True, word)


class TestRandomKeyRingsRollEachDungeon(ZnxTestBase):
    """Random key rings stay, and each dungeon's part carries its roll; Mixed
    silver rupees and Random shop slots too. Under any other option each part is
    its first value."""

    options = {"keys": "anywhere", "key_rings": "roll", "silver_rupees": "mixed", "shopsanity": True, "shop_slots": "roll"}

    def test_each_part_rolled(self) -> None:
        values = self.world.setting_values
        for id_, option, count, among in (
            ("key-rings", "random", 8, {"rings", "singles"}),
            ("silver-rupees", "mixed", 17, {"shuffled", "pouches"}),
            ("shop-slots", "random", 8, {str(n) for n in range(1, 9)}),
        ):
            self.assertEqual(values[id_], option)
            parts = [v for k, v in values.items() if k.startswith(f"{id_}@")]
            self.assertEqual(len(parts), count)
            self.assertTrue(set(parts) <= among, parts)


class TestPartsRollOnlyUnderTheirOption(unittest.TestCase):
    def test_first_value_otherwise(self) -> None:
        import random

        from .. import split

        rng = random.Random(3)
        rolled = [split.parts({"key-rings": "random"}, rng) for _ in range(16)]
        self.assertEqual({r["key-rings@1"] for r in rolled}, {"rings", "singles"})
        self.assertEqual(set(split.parts({"key-rings": "on"}, rng).values()), {"singles", "shuffled", "4"})


class TestRolledPicksEachOfItsOptions(unittest.TestCase):
    def test_both_turn_up(self) -> None:
        import random

        rng = random.Random(7)
        seen = {rolled({"fortress-keys": "mixed"}, rng)["fortress-keys"] for _ in range(32)}
        self.assertEqual(seen, {"rings", "singles"})
        self.assertEqual(rolled({"fortress-keys": "rings"}, rng)["fortress-keys"], "rings")
        ages = {rolled({"starting-age": "random"}, rng)["starting-age"] for _ in range(32)}
        self.assertEqual(ages, {"child", "adult"})


class MapsCompassesLand:
    """Each map and compass copy is placed before the main fill, at a check
    its pick lets it land at."""

    pick = ""

    def test_each_copy_where_its_pick_lets_it(self) -> None:
        lands = LANDS[self.pick]
        placed = [
            location
            for location in self.multiworld.get_locations(self.player)
            if location.item and location.item.player == self.player and location.item.name in COPIES
        ]
        self.assertEqual(len(placed), len(COPIES))
        for location in placed:
            with self.subTest(location.name):
                self.assertTrue(lands(COPIES[location.item.name], location.dungeon))


class TestMapsCompassesOwnDungeon(MapsCompassesLand, ZnxTestBase):
    pick = "own-dungeon"
    options = {"maps_compasses": "own_dungeon"}


class TestMapsCompassesAnyDungeon(MapsCompassesLand, ZnxTestBase):
    pick = "any-dungeon"
    options = {"maps_compasses": "any_dungeon"}


class TestMapsCompassesOverworld(MapsCompassesLand, ZnxTestBase):
    pick = "overworld"
    options = {"maps_compasses": "overworld"}

    def test_starting_checks_stay_open(self) -> None:
        """The main fill needs checks in reach with nothing found, or it
        runs out of places for the Bomb Bag (#1621)."""
        for seed in (14305456257769860081, 706989028075349614, 299371934535700398):
            with self.subTest(seed=seed):
                self.world_setup(seed)
                still_open = [check for check in self.world.starting_checks() if not check.item]
                self.assertGreaterEqual(len(still_open), KEPT)


class TestTightOpeningAsksForAWayOnEarly(ZnxTestBase):
    """A child behind a closed forest and locked houses starts with three
    checks. AP's fill places something that opens more there first, or it
    runs out of room for the rest."""

    options = {"lock_overworld_doors": True, "open_forest": "closed"}

    def test_one_item_that_opens_more_is_early(self) -> None:
        opened = len(self.world.starting_checks())
        self.assertLess(opened, FREE)
        [(name, count)] = self.multiworld.early_items[self.player].items()
        self.assertEqual(count, 1)
        self.assertGreater(len(self.world.starting_checks(self.get_item_by_name(name))), opened)


class TestOpenDoorsAskForNothingEarly(ZnxTestBase):
    options = {"open_forest": "closed"}

    def test_nothing_is_early(self) -> None:
        self.assertGreaterEqual(len(self.world.starting_checks()), FREE)
        self.assertEqual(self.multiworld.early_items[self.player], {})
