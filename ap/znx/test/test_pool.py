"""The pool the options deal: what they add, how much a pack gives, what
fills the rest and what turns to traps."""

import unittest
from collections import Counter
from random import Random

from Options import OptionError

from ..exported import ITEM_NAME_TO_ID, JUNK, SHARES, TRAP, TRAPPABLE, TURNS
from ..pool import USUAL, counted, dealt, roomy, settled, traded, trapped
from . import ZnxTestBase

HEART = TURNS["brings"]["recovery-heart"]
FISH = "filler-fish"


def named(rows) -> Counter:
    """The items `rows` hold after the trade, whatever filled each."""
    out = Counter()
    for (item, _), count in traded(rows).items():
        out[item] += count
    return out


class TestAddedItemsTakeTheCheapestRupees(ZnxTestBase):
    """What the mask and Bombchu Bag options add takes the place of the
    cheapest rupees, as in the app's deal."""

    # Off, so the pool names each item as its rows do.
    options = {"shuffle_masks": True, "bombchus": "bag", "progressive_items": False}

    def test_each_takes_a_rupee(self) -> None:
        world = self.multiworld.worlds[self.player]
        held = world.rows()
        before = named(row for row in held if not row.get("added"))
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

    def test_a_key_past_the_key_chests_takes_a_chest_s_rupee(self) -> None:
        rows = [
            {"item": JUNK[2], "count": 5, "junk": True},
            {"item": JUNK[2], "count": 1, "junk": True, "source": "filler-keys", "adds": [{"count": -3, "when": "a"}]},
        ]
        got = [(row.get("source"), row["count"]) for row in counted(rows, lambda _: True)]
        self.assertEqual(got, [(None, 3)])
        got = [(row.get("source"), row["count"]) for row in counted(rows, lambda _: False)]
        self.assertEqual(got, [(None, 5), ("filler-keys", 1)])
        # One that filled in for another item goes first.
        rows.append({"item": JUNK[2], "count": 1, "source": "filler-keys"})
        got = [(row.get("source"), row["count"]) for row in counted(rows, lambda _: True)]
        self.assertEqual(got, [(None, 4)])


class TestTradeOrder(unittest.TestCase):
    """The trade on its own: the cheapest rupee left first, and an item
    with none left is left out."""

    def test_cheapest_first(self) -> None:
        rows = [
            {"item": JUNK[2], "count": 1, "junk": True},
            {"item": JUNK[0], "count": 1, "junk": True},
            {"item": "Fake Bag", "count": 2, "added": True},
        ]
        self.assertEqual(named(rows), Counter({"Fake Bag": 2}))

    def test_only_junk_rows(self) -> None:
        """A pot's Green Rupee shares the chest's name, but the trade
        takes only the chest's."""
        rows = [
            {"item": JUNK[0], "count": 1},
            {"item": JUNK[1], "count": 1, "junk": True},
            {"item": "Fake Bag", "count": 1, "added": True},
        ]
        self.assertEqual(named(rows), Counter({JUNK[0]: 1, "Fake Bag": 1}))

    def test_none_left_refuses_the_seed(self) -> None:
        rows = [
            {"item": JUNK[1], "count": 1, "junk": True},
            {"item": "Fake Bag", "count": 1, "added": True},
            {"item": "Fake Meter", "count": 1, "added": True},
        ]
        with self.assertRaisesRegex(OptionError, "for Fake Meter:"):
            traded(rows)


class TestRoomForSouls(unittest.TestCase):
    """With too little to trade, Link starts with the souls no rule asks
    for, as few as make the room."""

    @staticmethod
    def rows(rupees: int) -> list:
        soul = lambda name, **idle: {"item": f"Fake {name}'s Soul", "count": 1, "added": True, **idle}
        return [
            {"item": JUNK[0], "count": rupees, "junk": True},
            soul("Bat"),
            soul("Bug", idle=2),
            soul("Crow", idle=1),
        ]

    def test_a_pool_with_room_starts_none(self) -> None:
        rows = self.rows(3)
        self.assertEqual(roomy(rows), (rows, []))

    def test_the_first_idle_one_makes_room(self) -> None:
        rows, started = roomy(self.rows(2))
        self.assertEqual(started, ["Fake Crow's Soul"])
        self.assertEqual(named(rows), Counter({"Fake Bat's Soul": 1, "Fake Bug's Soul": 1}))

    def test_one_its_setting_wakes_stays_in_the_pool(self) -> None:
        rows = [{**row, "woken": "fake-drops"} if row.get("idle") == 1 else row for row in self.rows(2)]
        starts = lambda on: roomy(counted(rows, lambda _: True, {**USUAL, "fake-drops": on}))[1]
        self.assertEqual(starts(False), ["Fake Crow's Soul"])
        self.assertEqual(starts(True), ["Fake Bug's Soul"])

    def test_a_pool_they_cant_fit_is_refused_whole(self) -> None:
        rows, started = roomy([*self.rows(1), {"item": "Fake Bag", "count": 1, "added": True}])
        self.assertEqual(started, [])
        with self.assertRaisesRegex(OptionError, "Fake Bug's Soul"):
            traded(rows)


class TestTradePastTheRupees(unittest.TestCase):
    """With no rupee left, an added item takes a Recovery Heart, then ammo
    past the last of its kind, as the app's deal does."""

    def test_a_heart_then_a_second_pack(self) -> None:
        bombs, arrows = "Bombs (5)", "Arrows (10)"
        rows = [
            {"item": HEART, "count": 1, "source": "filler-breakables"},
            {"item": bombs, "count": 2},
            {"item": arrows, "count": 1},
            {"item": "Fake Bag", "count": 2, "added": True},
        ]
        self.assertEqual(named(rows), Counter({"Fake Bag": 2, bombs: 1, arrows: 1}))
        rows[-1]["count"] = 3
        with self.assertRaisesRegex(OptionError, "for Fake Bag:"):
            traded(rows)

    def test_a_cow_s_rupee_frees_a_key_copy_s(self) -> None:
        """The copy comes in after the cow's rupee, so it takes that one and
        leaves its own to the added item. With no copy the rupee is too late."""
        rows = [
            {"item": JUNK[2], "count": 2, "source": "filler-keys"},
            {"item": "Fake Key", "count": 1, "copy": True},
            {"item": "Fake Bag", "count": 1, "added": True},
        ]
        self.assertEqual(named(rows), Counter({JUNK[2]: 1, "Fake Key": 1, "Fake Bag": 1}))
        rows[-1]["count"] = 2
        with self.assertRaisesRegex(OptionError, "for Fake Bag:"):
            traded(rows)

    def test_a_filler_source_s_rupee_goes_after_a_chest_s(self) -> None:
        """Its pick is still to come."""
        rows = [
            {"item": JUNK[1], "count": 1, "junk": True, "source": FISH},
            {"item": JUNK[1], "count": 1, "junk": True},
            {"item": "Fake Bag", "count": 1, "added": True},
        ]
        self.assertEqual(traded(rows), Counter({(JUNK[1], FISH): 1, ("Fake Bag", None): 1}))


class TestWhatFillsThePool(unittest.TestCase):
    """What a source filled turns into its pick, then the cheapest rupees
    into ammo."""

    def settle(self, slots: dict, **values) -> Counter:
        values = {attr.replace("_", "-"): value for attr, value in values.items()}
        return settled(Counter(slots), {**USUAL, **values}, Random(1))

    def test_only_the_source_s_own_slots_turn(self) -> None:
        blue, gold = JUNK[1], TURNS["brings"]["gold"]
        slots = {(blue, FISH): 2, (blue, None): 3}
        self.assertEqual(self.settle(slots), Counter({blue: 5}))
        self.assertEqual(self.settle(slots, filler_fish="gold"), Counter({gold: 2, blue: 3}))

    def test_ammo_comes_in_the_seed_s_packs(self) -> None:
        slots = {(JUNK[1], FISH): 40}
        for size, packs in (("vanilla", TURNS["rolled"]), ("normal", TURNS["packs"]["normal"].values())):
            out = self.settle(slots, filler_fish="ammo", pack_sizes=size)
            self.assertEqual(out.total(), 40)
            self.assertLessEqual(set(out), set(packs))
            self.assertEqual(len(out), 6)

    def test_the_cheapest_rupees_go_first_and_purple_never(self) -> None:
        green, blue, red, purple = JUNK
        slots = {(purple, None): 2, (red, None): 1, (blue, None): 1, (green, None): 2}
        half = self.settle(slots, rupees_for_ammo=50)
        self.assertEqual((half[green], half[blue], half[red], half[purple]), (0, 1, 1, 2))
        whole = self.settle(slots, rupees_for_ammo=100)
        self.assertEqual((whole[red], whole[purple], whole.total()), (0, 2, 6))


class TestPacksNameTheirKind(ZnxTestBase):
    """Sized packs go by names with no count, one a kind, and no counted
    form is left in the pool."""

    options = {"pack_sizes": "plentiful", "pots": True}

    def test_one_name_a_kind(self) -> None:
        pool = self.multiworld.worlds[self.player].pool()
        packs = {name for name in TURNS["ammo"] if name.endswith(" Pack")}
        self.assertEqual(len(packs), 6)
        self.assertEqual({item for item in pool if item in TURNS["ammo"]}, packs)
        self.assertNotIn("Small Magic Jar", pool)


class TestEveryNameThePoolTurnsIntoHasAnId(unittest.TestCase):
    def test_ids(self) -> None:
        names = set(TURNS["ammo"]) | set(TURNS["rolled"]) | set(TURNS["traded"]) | TRAPPABLE
        names |= {name for name in TURNS["brings"].values() if name}
        for packs in TURNS["packs"].values():
            names |= set(packs) | set(packs.values())
        self.assertLessEqual(names, set(ITEM_NAME_TO_ID))


class TestIceTrapsTakeTheirShare(ZnxTestBase):
    """Mayhem: every item a trap may take, after the trade, is a trap,
    and no other item goes."""

    options = {"ice_traps": "mayhem", "shuffle_masks": True, "progressive_items": False}

    def test_every_trappable_item(self) -> None:
        world = self.multiworld.worlds[self.player]
        counts = dealt(world.rows(), world.setting_values, world.random)
        trappable = Counter({item: n for item, n in counts.items() if item in TRAPPABLE})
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
        counts = Counter({JUNK[0]: 11, "Fake Sword": 1})
        out = trapped(counts, SHARES["some"], Random(1))
        self.assertEqual(out, Counter({JUNK[0]: 9, "Fake Sword": 1, TRAP: 2}))

    def test_off_traps_nothing(self) -> None:
        counts = Counter({JUNK[0]: 3})
        self.assertEqual(trapped(counts, SHARES["off"], Random(1)), counts)
