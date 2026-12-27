"""What the stones and the dedicated hints say, picked from where a fill put
this slot's items."""

import random
import unittest
from types import SimpleNamespace

from BaseClasses import CollectionState, ItemClassification

from .. import stones
from ..exported import DEDICATED, HASHES, WORLD
from ..stones import STONES
from . import ZnxTestBase, ap_value
from .test_output import apznx

AREAS = {check["hash"]: check["area"] for check in WORLD["checks"]}


class TestHints(ZnxTestBase):
    options = {"hints": "always"}
    run_default_tests = False

    def test_stones_hint_this_slot_s_progression(self) -> None:
        _, seed, placements = apznx(self)
        lines = {
            (location.item.name, location.area)
            for location in self.multiworld.get_locations(self.player)
            if location.address is not None and location.item.advancement
        }
        self.assertEqual(len(seed["hints"]), min(STONES, len(lines)))
        said = {(h["item"], AREAS[str(h["own"])]) for h in seed["hints"]}
        self.assertEqual(len(said), len(seed["hints"]), "two stones say the same thing")
        for h in seed["hints"]:
            location = next(loc for loc in self.multiworld.get_locations() if HASHES.get(loc.name) == str(h["own"]))
            self.assertTrue(location.item.advancement)
            self.assertEqual(placements[str(h["own"])], {"own": h["item"]})
        # Nothing here reads the Way, which is slow to work out in a big room.
        self.assertEqual(self.world.way, [])


class TestTheWay(ZnxTestBase):
    """Each stone names an item Link can't win without, earliest first, and
    none is left for a barren area."""

    options = {"hints": "always", "hint_distribution": "the_way", "barren_hints": 5}
    run_default_tests = False

    def test_each_hinted_item_is_needed(self) -> None:
        _, seed, _ = apznx(self)
        filled = {HASHES[loc.name]: loc for loc in self.multiworld.get_locations() if loc.address is not None}
        told = [filled[str(h["own"])] for h in seed["hints"]]
        self.assertTrue(told)
        for location in told:
            state = CollectionState(self.multiworld)
            state.sweep_for_advancements([loc for loc in self.multiworld.get_filled_locations() if loc is not location])
            self.assertFalse(self.multiworld.has_beaten_game(state, self.player), location.name)
        # The first is in reach with nothing found, past what's free.
        spheres = list(self.multiworld.get_spheres())
        at = [next(n for n, sphere in enumerate(spheres) if location in sphere) for location in told]
        self.assertEqual(at, sorted(at))


class TestBarren(ZnxTestBase):
    options = {"hints": "always", "hint_distribution": "everything", "hint_clarity": "place", "barren_hints": 5}
    run_default_tests = False

    def test_a_barren_area_holds_nothing_needed_and_no_stone_sends_link_there(self) -> None:
        _, seed, _ = apznx(self)
        skipped = [h["barren"] for h in seed["hints"] if "barren" in h]
        self.assertTrue(skipped)
        self.assertEqual(len(set(skipped)), len(skipped))
        self.assertEqual(len(seed["hints"]), STONES)
        self.assertFalse({location.area for location in self.world.way}.intersection(skipped))
        named = {AREAS[str(h["own"])] for h in seed["hints"] if "own" in h}
        self.assertFalse(named.intersection(skipped))
        # Link wins with every one of them left alone.
        self.assertTrue(stones.skips(self.multiworld, self.player, skipped))


class TestBarrenWithASpareKey(TestBarren):
    """A key more than locks: two areas can hold what Link needs one of."""

    options = {**TestBarren.options, "keys": ap_value("keys", "anywhere"), "spare_small_keys": True}


def check(name: str, area: str, item: str = "Fake Rupee", owner: int = 1, player: int = 1, **more) -> SimpleNamespace:
    """A location of slot `player` holding slot `owner`'s `item`."""
    kind = more.pop("kind", ItemClassification.filler)
    held = SimpleNamespace(name=item, player=owner, code=5, classification=kind)
    held.advancement = kind == ItemClassification.progression
    return SimpleNamespace(**{"name": name, "area": area, "player": player, "address": 1, "item": held, **more})


class TestPicks(unittest.TestCase):
    """The picks over made-up checks."""

    def said(self, locations: list, needed: list = (), seed: int = 7, **values) -> list[dict]:
        picked = {"hint-distribution": "everything", "hint-clarity": "area", "barren-hints": 0, **values}
        hashes = {location.name: str(n) for n, location in enumerate(locations)}
        rolls = random.Random(seed)
        skipped = stones.barren(locations, 1, list(needed), picked["barren-hints"], rolls, lambda _: True)
        return stones.hints(locations, 1, {2: "Zelda"}, hashes, picked, list(needed), skipped, rolls)

    def test_an_area_with_another_slot_s_progression_is_not_barren(self) -> None:
        gem = check("Pot 1", "fake-hill", "Fake Gem", owner=2, kind=ItemClassification.progression)
        spare = check("Pot 2", "fake-lake", "Fake Ring", owner=2, kind=ItemClassification.useful)
        need = check("Pot 3", "fake-cave", "Fake Bow", kind=ItemClassification.progression)
        # A check left vanilla is no reason to name its area.
        kept = check("Pot 4", "fake-well", address=None)
        found = stones.barren([gem, spare, need, kept], 1, [need], 5, random.Random(7), lambda _: True)
        self.assertEqual(found, ["fake-lake"])

    def test_barren_areas_link_can_t_skip_together_lose_the_later_one(self) -> None:
        # Two areas hold both copies of a key between them, and Link needs one.
        pots = [check("Pot 1", "fake-hill"), check("Pot 2", "fake-lake"), check("Pot 3", "fake-cave")]
        drawn = stones.barren(pots, 1, [], 5, random.Random(7), lambda _: True)
        self.assertEqual(sorted(drawn), ["fake-cave", "fake-hill", "fake-lake"])
        one = lambda areas: not {"fake-hill", "fake-lake"} <= set(areas)
        later = max(drawn.index("fake-hill"), drawn.index("fake-lake"))
        self.assertEqual(stones.barren(pots, 1, [], 5, random.Random(7), one), drawn[:later] + drawn[later + 1 :])

    def test_a_barren_area_link_can_t_skip_alone_is_dropped(self) -> None:
        # One area holds both copies of a key, and Link needs one.
        pots = [check("Pot 1", "fake-hill"), check("Pot 2", "fake-hill")]
        drawn = lambda skips: stones.barren(pots, 1, [], 5, random.Random(7), skips)
        self.assertEqual(drawn(lambda _: True), ["fake-hill"])
        self.assertEqual(drawn(lambda areas: not areas), [])

    def test_a_trap_is_never_named(self) -> None:
        trap = check("Pot 1", "fake-hill", "Ice Trap", kind=ItemClassification.trap)
        self.assertEqual(self.said([trap, check("Pot 2", "fake-hill")]), [{"item": 5, "own": 1}])

    def test_a_line_is_said_once(self) -> None:
        pots = [check("Pot 1", "fake-hill"), check("Pot 2", "fake-hill"), check("Pot 3", "fake-lake")]
        self.assertEqual(len(self.said(pots)), 2)
        self.assertEqual(len(self.said(pots, **{"hint-clarity": "place"})), 3)

    def test_the_same_seed_gives_the_same_hints(self) -> None:
        pots = [check(f"Pot {n}", f"fake-{n}") for n in range(60)]
        pick = lambda seed: self.said(pots, seed=seed, **{"barren-hints": 5})
        self.assertEqual(pick(7), pick(7))
        self.assertNotEqual(pick(7), pick(8))

    def test_another_slot_s_check_goes_by_its_names(self) -> None:
        # Its world may not be ours, so it has no area.
        theirs = check("Fake Pot 3", "", player=2)
        del theirs.area
        want = {"item": 5, "player": "Zelda", "location": "Fake Pot 3"}
        self.assertEqual(self.said([theirs]), [want])


class TestDedicatedHints(ZnxTestBase):
    # The diary asks where the Hookshot waits. A token reward names what
    # its own check holds, which the app reads from its placement.
    options = {"dampes_diary": True, "ten_token_hint": True}
    run_default_tests = False

    def test_each_line_names_where_this_slot_s_copy_waits(self) -> None:
        _, seed, placements = apznx(self)
        [wanted] = DEDICATED["dampes-diary"]
        [answer] = seed["dedicated"]
        self.assertIn(self.world.item_id_to_name[answer["item"]], wanted)
        self.assertEqual(placements[str(answer["own"])], {"own": answer["item"]})

    def test_a_line_answers_once_and_never_for_another_slot(self) -> None:
        mine = check("Fake Pot 3", "", "Fake Gem", player=2)
        theirs = check("Fake Pot 1", "", "Fake Gem", owner=2)
        asked = [["Fake Gem"], ["Fake Gem", "Progressive Fake Gem"], ["Fake Bow"]]
        found = stones.dedicated([theirs, mine], 1, {2: "Zelda"}, {}, asked)
        self.assertEqual(found, [{"item": 5, "player": "Zelda", "location": "Fake Pot 3"}])
