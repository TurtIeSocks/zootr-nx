"""The starts a world rolls itself."""

import random
import unittest
from itertools import chain, repeat
from unittest.mock import patch

from BaseClasses import CollectionState, LocationProgressType

from .. import VICTORY, doors, spawns
from ..exported import WORLD
from . import ZnxTestBase
from .test_output import apznx

TABLE = WORLD["spawns"]


class TestRoll(unittest.TestCase):
    def test_each_age_starts_its_own_and_the_adult_in_another_area(self) -> None:
        for seed in range(200):
            starts = spawns.roll(TABLE, random.Random(seed))
            self.assertEqual({age: s["age"] for age, s in starts.items()}, {"child": "child", "adult": "adult"})
            self.assertNotEqual(starts["child"]["area"], starts["adult"]["area"], seed)

    def test_pins_name_the_starts_they_came_from(self) -> None:
        starts = spawns.roll(TABLE, random.Random(1))
        self.assertEqual(spawns.pinned(TABLE, spawns.pins(starts)), starts)

    def test_vanilla_is_two_of_the_starts(self) -> None:
        self.assertEqual(set(spawns.vanilla(TABLE)), {"child", "adult"})


class TestVanilla(ZnxTestBase):
    def test_link_wakes_at_his_vanilla_start(self) -> None:
        opening = self.world.get_region(WORLD["opening"])
        child = spawns.vanilla(TABLE)["child"]["place"]
        self.assertEqual([e.connected_region.name for e in opening.exits], [child])

    def test_the_seed_carries_no_starts(self) -> None:
        _, seed, _ = apznx(self)
        self.assertNotIn("spawns", seed["rolls"])


class TestShuffled(ZnxTestBase):
    options = {"shuffle_spawns": True}

    def test_link_wakes_at_his_rolled_start(self) -> None:
        opening = self.world.get_region(WORLD["opening"])
        child = self.world.starts["child"]["place"]
        self.assertEqual([e.connected_region.name for e in opening.exits], [child])

    def test_return_to_start_leads_to_each_ages_start(self) -> None:
        for age, start in self.world.starts.items():
            hub = self.world.get_region(TABLE["hubs"][age])
            self.assertIn(start["place"], {e.connected_region.name for e in hub.exits}, age)

    def test_the_whole_pool_beats_the_seed(self) -> None:
        state = self.multiworld.get_all_state()
        self.assertTrue(state.has(VICTORY, self.player))

    def test_the_seed_carries_the_starts(self) -> None:
        _, seed, _ = apznx(self)
        self.assertEqual(seed["rolls"]["spawns"], spawns.pins(self.world.starts))


class TestADeadEndStartRollsAgain(ZnxTestBase):
    """A child who starts at the Colossus, songs vanilla, never leaves:
    the world rolls the starts again."""

    options = {"shuffle_spawns": True}

    def world_setup(self, *args, **kwargs) -> None:
        colossus = next(s for s in TABLE["starts"] if s["age"] == "child" and s["area"] == "desert-colossus")
        real, rolls = spawns.roll, iter([{"child": colossus, "adult": spawns.vanilla(TABLE)["adult"]}])

        def roll(table, random):
            return next(rolls, None) or real(table, random)

        with patch.object(spawns, "roll", roll):
            super().world_setup(*args, **kwargs)

    def test_the_seed_is_beaten_from_the_new_starts(self) -> None:
        self.assertNotEqual(self.world.starts["child"]["area"], "desert-colossus")
        opening = self.world.get_region(WORLD["opening"])
        self.assertEqual([e.connected_region.name for e in opening.exits], [self.world.starts["child"]["place"]])
        self.assertTrue(self.multiworld.get_all_state().has(VICTORY, self.player))


class TestAStartNoDoorLayoutBeatsRollsAgain(ZnxTestBase):
    """A child who starts in the desert leaves by the Spirit Temple's door
    alone. While it might lead to every dungeon he gets out, and he never
    does once it leads to one."""

    options = {"shuffle_spawns": True, "shuffle_dungeon_entrances": "on_ganon", "door_of_time": "closed"}
    # How often the start comes up before another does.
    times = 1

    def world_setup(self, *args, **kwargs) -> None:
        desert = next(s for s in TABLE["starts"] if s["age"] == "child" and s["area"] == "desert-colossus")
        vanilla = spawns.vanilla(TABLE)
        self.hopeless = {"child": desert, "adult": vanilla["adult"]}
        # Rolled, the starts after it could be hopeless too, until none is left.
        rolls = chain(repeat(self.hopeless, self.times), repeat(vanilla))
        with patch.object(spawns, "roll", lambda table, random: next(rolls)):
            super().world_setup(*args, **kwargs)

    def test_the_seed_is_beaten_from_the_new_starts(self) -> None:
        self.assertNotEqual(self.world.starts, self.hopeless)
        self.assertTrue(self.multiworld.get_all_state().has(VICTORY, self.player))


class TestDoorsThatTakeTurnsRollAgain(TestAStartNoDoorLayoutBeatsRollsAgain):
    """The same start, where each layout gets stuck at its last door: put
    first the next time, that one finds a target and another doesn't."""

    def world_setup(self, *args, **kwargs) -> None:
        place = doors.Doors.place

        def stuck(roll, sources):
            return sources[-1] if roll.world.starts == self.hopeless else place(roll, sources)

        with patch.object(doors.Doors, "place", stuck):
            super().world_setup(*args, **kwargs)


class TestAStartThatKeepsComingUpRollsAgain(TestDoorsThatTakeTurnsRollAgain):
    """The desert came up three times running for a seed or two in 450, and
    the generation gave up after its fourth start."""

    times = 6

    def world_setup(self, *args, **kwargs) -> None:
        # They take 150 of the 200 rolls. On a seed of its own each time, 1
        # run in 900 found no layout in the rest.
        super().world_setup(seed=1)


class TestRoomy(ZnxTestBase):
    run_default_tests = False

    def test_a_check_that_only_takes_filler_is_no_room(self) -> None:
        self.assertTrue(self.world.roomy())
        for check in self.world.starting_checks():
            check.progress_type = LocationProgressType.EXCLUDED
        self.assertFalse(self.world.roomy())

    def test_an_event_in_reach_opens_its_checks(self) -> None:
        # The first event Link reaches, now asked for by a check he starts with.
        opened = self.world.starting_checks()
        state = CollectionState(self.multiworld)
        event = next(e for e in self.world.get_locations() if e.address is None and e.can_reach(state))
        opened[0].access_rule = lambda state: state.has(event.item.name, self.player)
        self.assertEqual(self.world.starting_checks(), opened)

    def test_the_pool_needs_checks_that_take_more_than_filler(self) -> None:
        self.assertTrue(self.world.fits())
        kept_in = [item for item in self.multiworld.itempool if not item.excludable]
        for check in list(self.multiworld.get_locations(self.player))[len(kept_in) - 1 :]:
            check.progress_type = LocationProgressType.EXCLUDED
        self.assertFalse(self.world.fits())


class TestShuffledWithEveryDoor(TestShuffled):
    options = {
        "shuffle_spawns": True,
        "shuffle_dungeon_entrances": "on_ganon",
        "shuffle_overworld_entrances": True,
        "mixed_entrance_pools": True,
        "decoupled_entrances": True,
    }
