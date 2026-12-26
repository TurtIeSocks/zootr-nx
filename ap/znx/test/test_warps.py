"""Where the warp songs and owls a world rolls itself land."""

import random
import unittest

from .. import VICTORY, spawns, warps
from ..exported import WORLD
from . import ZnxTestBase
from .test_output import apznx

TABLE = WORLD["spawns"]
KINDS = WORLD["warps"]
SONGS, OWLS = KINDS


class TestRoll(unittest.TestCase):
    def test_no_two_warps_nor_a_start_share_an_area(self) -> None:
        for seed in range(200):
            rng = random.Random(seed)
            starts = spawns.roll(TABLE, rng)
            landings = warps.roll(KINDS, TABLE, starts, rng)
            self.assertEqual(set(landings), {*SONGS["warps"], *OWLS["warps"]})
            areas = [s["area"] for s in starts.values()] + [to["child"]["area"] for to in landings.values()]
            self.assertEqual(len(areas), len(set(areas)), seed)

    def test_a_song_lands_both_ages_on_one_spot(self) -> None:
        for landing in SONGS["landings"]:
            child, adult = (landing[age].split("/")[1] for age in ("child", "adult"))
            self.assertEqual(child, adult)

    def test_an_owl_never_lands_at_the_temple_of_time(self) -> None:
        spots = {landing["child"].split("/")[1] for landing in OWLS["landings"]}
        self.assertNotIn("light-prelude", spots)

    def test_pins_name_the_landings_they_came_from(self) -> None:
        landings = warps.roll(KINDS, TABLE, {}, random.Random(1))
        self.assertEqual(warps.pinned(TABLE, warps.pins(KINDS, landings)), landings)

    def test_a_kind_left_off_rolls_nothing(self) -> None:
        kinds = warps.shuffled(KINDS, {SONGS["setting"]: True, OWLS["setting"]: False})
        self.assertEqual(set(warps.roll(kinds, TABLE, {}, random.Random(1))), set(SONGS["warps"]))


class TestVanilla(ZnxTestBase):
    def test_each_song_lands_at_its_pad(self) -> None:
        for warp, ways in SONGS["warps"].items():
            for age, way in ways.items():
                led = self.world.get_entrance(f"{warp} as {age}").connected_region.name
                self.assertEqual(led, way["to"], warp)

    def test_the_seed_carries_no_warps(self) -> None:
        _, seed, _ = apznx(self)
        self.assertNotIn("warps", seed["rolls"])


class TestShuffled(ZnxTestBase):
    options = {"shuffle_warp_songs": True, "shuffle_owl_drops": True}

    def test_each_warp_leads_where_it_rolled(self) -> None:
        for warp, landing in self.world.landings.items():
            for age, start in landing.items():
                led = self.world.get_entrance(f"{warp} as {age}").connected_region.name
                self.assertEqual(led, start["place"], warp)

    def test_the_whole_pool_beats_the_seed(self) -> None:
        self.assertTrue(self.multiworld.get_all_state().has(VICTORY, self.player))

    def test_the_seed_carries_the_landings(self) -> None:
        _, seed, _ = apznx(self)
        self.assertEqual(warps.pinned(TABLE, seed["rolls"]["warps"]), self.world.landings)


class TestSongsAlone(TestShuffled):
    """With every door home, only a warp reaches the Shadow Temple, so most
    rolls lose and a later one has to win."""

    options = {"shuffle_warp_songs": True}

    def test_the_world_holds_every_place_a_warp_might_land(self) -> None:
        held = {region.name for region in self.multiworld.get_regions(self.player)}
        self.assertLessEqual(warps.places([SONGS], TABLE), held)


class TestShuffledWithEveryDoor(TestShuffled):
    options = {
        "shuffle_spawns": True,
        "shuffle_warp_songs": True,
        "shuffle_owl_drops": True,
        "shuffle_dungeon_entrances": "on_ganon",
        "shuffle_overworld_entrances": True,
        "mixed_entrance_pools": True,
        "decoupled_entrances": True,
    }
