"""AP's default tests (every location reachable with everything, the
goal set, a fill that completes) for each option's other values."""

import json
import os
import unittest
from collections import Counter
from itertools import product

from BaseClasses import LocationProgressType
from Options import OptionError
from .. import COPIES, KEPT, LANDS, counted, dealt, rolled, traded, trapped
from ..exported import JUNK, OPTIONS, SHARES, TRAP, WORLD, golden
from ..options import ZnxOptions, attr, setting_values
from . import ZnxTestBase, ap_value


def other_values(entry: dict) -> list:
    if entry["kind"] == "toggle":
        return [not entry["default"]]
    if entry["kind"] == "number":
        return [n for n in (entry["min"], entry["max"]) if n != entry["default"]]
    return [ap_value(entry["id"], option["id"]) for option in entry["options"] if option["id"] != entry["default"]]


for entry in OPTIONS:
    for value in other_values(entry):
        name = f"Test_{attr(entry['id'])}_{value}"
        globals()[name] = type(name, (ZnxTestBase,), {"options": {attr(entry["id"]): value}})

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
        globals()[name] = type(name, (ZnxTestBase,), {"options": options})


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



class TestAddedItemsTakeTheCheapestRupees(ZnxTestBase):
    """What the mask and Bombchu Bag options add takes the place of the
    cheapest rupees, as in the app's deal."""

    # Off, so the pool names each item as its rows do.
    options = {"shuffle_masks": True, "bombchus": "bag", "progressive_items": False}

    def test_each_takes_a_rupee(self) -> None:
        world = self.multiworld.worlds[self.player]
        held = world.rows()
        before = traded(row for row in held if not row.get("added"))
        added = Counter()
        for row in held:
            if row.get("added"):
                added[row["item"]] += row["count"]
        # The masks and bags, past the Magic Meter, which Shuffle the Magic
        # Meter adds.
        always = sum(row["count"] for row in held if row.get("added") and row["item"] == "Magic Meter")
        self.assertEqual(added.total(), always + 8 + 3)
        pool = world.pool()
        self.assertEqual(pool.total(), before.total())
        for item, count in added.items():
            self.assertEqual(pool[item], before[item] + count, item)
        takeable = Counter()
        for row in held:
            if row.get("junk"):
                takeable[row["item"]] += row["count"]
        lost = [before[rupee] - pool[rupee] for rupee in JUNK]
        self.assertEqual(sum(lost), added.total())
        for i, rupee in enumerate(JUNK):
            if lost[i]:
                self.assertTrue(all(lost[k] == takeable[c] for k, c in enumerate(JUNK[:i])), rupee)


class TestRowsCountTheirSums(unittest.TestCase):
    """A pool row's count is its base plus each add that holds, never
    below 0, and a row that comes to 0 is left out."""

    def test_sums(self) -> None:
        on = {"a", "b"}
        held = lambda add: add["when"] in on
        rows = [
            {"item": "Fake Rupee", "count": 2, "adds": [{"count": 3, "when": "a"}, {"count": -1, "when": "b"}, {"count": 5, "when": "c"}]},
            {"item": "Fake Bag", "count": 0, "adds": [{"count": 1, "when": "c"}]},
            {"item": "Fake Key", "count": 1, "adds": [{"count": -3, "when": "a"}]},
            {"item": "Fake Bow", "count": 1},
        ]
        got = {row["item"]: row["count"] for row in counted(rows, held)}
        self.assertEqual(got, {"Fake Rupee": 4, "Fake Bow": 1})


class TestTradeOrder(unittest.TestCase):
    """The trade on its own: the cheapest rupee left first, and an item
    with none left is left out."""

    def test_cheapest_first(self) -> None:
        rows = [
            {"item": JUNK[2], "count": 1, "junk": True},
            {"item": JUNK[0], "count": 1, "junk": True},
            {"item": "Fake Bag", "count": 2, "added": True},
        ]
        self.assertEqual(traded(rows), Counter({"Fake Bag": 2}))

    def test_only_junk_rows(self) -> None:
        """A pot's Green Rupee shares the chest's name, but the trade
        takes only the chest's."""
        rows = [
            {"item": JUNK[0], "count": 1},
            {"item": JUNK[1], "count": 1, "junk": True},
            {"item": "Fake Bag", "count": 1, "added": True},
        ]
        self.assertEqual(traded(rows), Counter({JUNK[0]: 1, "Fake Bag": 1}))

    def test_none_left_refuses_the_seed(self) -> None:
        rows = [
            {"item": JUNK[1], "count": 1, "junk": True},
            {"item": "Fake Bag", "count": 1, "added": True},
            {"item": "Fake Meter", "count": 1, "added": True},
        ]
        with self.assertRaisesRegex(OptionError, "for Fake Meter:"):
            traded(rows)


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


class TestIceTrapsTakeTheirShare(ZnxTestBase):
    """Mayhem: every item a trap may take, after the trade, is a trap,
    and no other item goes."""

    options = {"ice_traps": "mayhem", "shuffle_masks": True, "progressive_items": False}

    def test_every_trappable_item(self) -> None:
        world = self.multiworld.worlds[self.player]
        counts, trappable = dealt(world.rows())
        pool = world.pool()
        self.assertGreater(trappable.total(), 0)
        self.assertEqual(pool[TRAP], trappable.total())
        self.assertEqual(pool.total(), counts.total())
        for item, count in counts.items():
            self.assertEqual(pool[item], count - trappable[item], item)


class TestTrapShare(unittest.TestCase):
    """The share on its own: rounded up, picked only from what a trap may
    take."""

    def test_rounded_up(self) -> None:
        import random

        counts = Counter({"Fake Rupee": 11, "Fake Sword": 1})
        trappable = Counter({"Fake Rupee": 11})
        out = trapped(counts, trappable, SHARES["some"], random.Random(1))
        self.assertEqual(out[TRAP], 2)
        self.assertEqual(out["Fake Rupee"], 9)
        self.assertEqual(out["Fake Sword"], 1)

    def test_off_traps_nothing(self) -> None:
        import random

        counts = Counter({"Fake Rupee": 3})
        out = trapped(counts, Counter(counts), SHARES["off"], random.Random(1))
        self.assertEqual(out, counts)

    def test_the_trade_leaves_fewer_to_trap(self) -> None:
        rows = [
            {"item": JUNK[0], "count": 2, "junk": True, "trappable": True},
            {"item": "Fake Bag", "count": 1, "added": True},
        ]
        counts, trappable = dealt(rows)
        self.assertEqual(trappable, Counter({JUNK[0]: 1}))
        self.assertEqual(counts, Counter({JUNK[0]: 1, "Fake Bag": 1}))


class TestAdultStartOpensTheDoorAndForest(ZnxTestBase):
    """Adult forces the Door of Time and the forest open, as the app and
    our seed do, and starts Link where an adult wakes."""

    options = {"starting_age": "adult", "open_forest": False, "door_of_time": "closed"}

    def test_forced_and_started(self) -> None:
        world = self.multiworld.worlds[self.player]
        self.assertEqual(world.setting_values["open-forest"], "open")
        self.assertEqual(world.setting_values["door-of-time"], "open")
        opening = world.get_region(WORLD["opening"])
        adult = world.get_region(world.starts["adult"]["place"])
        self.assertEqual([e.connected_region for e in opening.exits], [adult])


SKIPS = next(e for e in OPTIONS if e["id"] == "skipped-cutscenes")


class TestSkippedCutscenesListsEverySkip(unittest.TestCase):
    def test_one_key_a_skip(self) -> None:
        labels = [o["label"] for o in SKIPS["options"]]
        self.assertEqual(len(labels), 32)
        self.assertEqual(len(set(labels)), 32)


class TestSkippedCutscenesWritesItsToggles(ZnxTestBase):
    """Two listed, Skip Cutscenes off: those two on, the rest off."""

    picked = [o["label"] for o in SKIPS["options"][:2]]
    options = {"skip_cutscenes": False, "skipped_cutscenes": picked}

    def test_listed_on_rest_off(self) -> None:
        values = self.multiworld.worlds[self.player].setting_values
        on = [o["label"] for o in SKIPS["options"] if values[o["id"]]]
        self.assertEqual(on, self.picked)


class TestSkipCutscenesTurnsEverySkipOn(ZnxTestBase):
    options = {"skip_cutscenes": True, "skipped_cutscenes": []}

    def test_all_on(self) -> None:
        values = self.multiworld.worlds[self.player].setting_values
        self.assertTrue(all(values[o["id"]] for o in SKIPS["options"]))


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


class TestMixedKeysRollEachDungeon(ZnxTestBase):
    """Mixed stays, and each dungeon's part carries its roll; Random shop
    slots too. Under any other option each part is its first value."""

    options = {"keys": "mixed", "shopsanity": True, "shop_slots": "roll"}

    def test_each_part_rolled(self) -> None:
        values = self.world.setting_values
        self.assertEqual((values["keys"], values["shop-slots"]), ("mixed", "random"))
        for id_, among in (("keys", {"rings", "singles"}), ("shop-slots", {str(n) for n in range(1, 9)})):
            parts = [v for k, v in values.items() if k.startswith(f"{id_}@")]
            self.assertEqual(len(parts), 8)
            self.assertTrue(set(parts) <= among, parts)


class TestPartsRollOnlyUnderTheirOption(unittest.TestCase):
    def test_first_value_otherwise(self) -> None:
        import random

        from .. import split

        rng = random.Random(3)
        rolled = [split.parts({"keys": "mixed"}, rng) for _ in range(16)]
        self.assertEqual({r["keys@1"] for r in rolled}, {"rings", "singles"})
        self.assertEqual(set(split.parts({"keys": "rings"}, rng).values()) - {"4"}, {"singles"})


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
