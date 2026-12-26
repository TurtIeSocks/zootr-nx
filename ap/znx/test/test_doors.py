"""The doors a world rolls itself."""

import random
import unittest
from types import SimpleNamespace
from unittest.mock import patch

from .. import VICTORY, doors
from . import ZnxTestBase

DOORS = doors.DOORS
Layout = doors.Layout


def kind(door: str) -> str:
    return DOORS[door]["kind"]


class TestLayout(unittest.TestCase):
    def test_on_leaves_ganons_castle_and_on_ganon_moves_it(self) -> None:
        on = Layout.of({doors.DUNGEONS: "on"}).moved
        every = Layout.of({doors.DUNGEONS: "on-ganon"}).moved
        self.assertEqual(set(every), {d for d in DOORS if kind(d) in ("into", "out")})
        self.assertEqual(set(every) - set(on), {d for d, row in DOORS.items() if row["ganon"]})
        self.assertEqual(Layout.of({}).moved, ())

    def test_overworld_moves_the_overworld_alone(self) -> None:
        moved = Layout.of({doors.OVERWORLD: True}).moved
        self.assertEqual(set(moved), {d for d in DOORS if kind(d) == "overworld"})

    def test_bosses_move_the_boss_doors_alone(self) -> None:
        moved = Layout.of({doors.BOSSES: "on"}).moved
        self.assertEqual(set(moved), {d for d in DOORS if kind(d) in ("boss-into", "boss-out")})
        self.assertEqual(len(moved), 16)

    def test_rooms_and_grottos_each_move_alone(self) -> None:
        for word, count in (("interior", 58), ("grotto", 66)):
            moved = Layout.of({doors.MADE[word]: True}).moved
            self.assertEqual(set(moved), {d for d in DOORS if kind(d) in (f"{word}-into", f"{word}-out")})
            self.assertEqual(len(moved), count)

    def test_a_made_door_left_home_joins_no_pool(self) -> None:
        tabled = Layout.of({doors.OVERWORLD: True, doors.MADE["grotto"]: True}).tabled()
        self.assertEqual({kind(d).partition("-")[0] for d in tabled}, {"into", "out", "overworld", "boss", "grotto"})

    def test_a_door_keeps_to_its_kind_unless_mixed(self) -> None:
        every = {doors.DUNGEONS: "on-ganon", doors.OVERWORLD: True, doors.BOSSES: "on"}
        every |= dict.fromkeys(doors.MADE.values(), True)
        split, mixed = Layout.of(every), Layout.of({**every, doors.MIXED: True})
        for door in split.moved:
            self.assertEqual({kind(t) for t in split.group(door)}, {kind(door)}, door)
            self.assertGreater(set(mixed.group(door)), set(split.group(door)) - {DOORS[door]["pair"]})

    def test_a_coupled_door_never_leads_back_beside_itself(self) -> None:
        values = {doors.OVERWORLD: True, doors.MIXED: True}
        coupled, decoupled = Layout.of(values), Layout.of({**values, doors.DECOUPLED: True})
        for door in coupled.moved:
            self.assertNotIn(DOORS[door]["pair"], coupled.group(door))
            self.assertIn(DOORS[door]["pair"], decoupled.group(door))

    def test_nothing_moved_keeps_each_doors_own_edges(self) -> None:
        own = [edge for row in DOORS.values() for edge in row["vanilla"]]
        self.assertEqual(doors.ways(Layout()), own)


class TestStuckDoors(unittest.TestCase):
    def test_the_latest_stuck_door_goes_first(self) -> None:
        """Two doors that only fit one way round, `b` first: `a` fails
        after `c`, then `b` fails after `a`."""
        table = doors.Doors.__new__(doors.Doors)
        table.might = {}
        table.layout = SimpleNamespace(moved=("a", "b", "c"))
        table.world = SimpleNamespace(random=random.Random(0), settled=lambda: True)
        tried = []

        def place(sources: list[str]) -> str | None:
            tried.append(sources)
            if sources[:2] == ["b", "a"]:
                return None
            return "b" if sources[0] == "a" else "a"

        with patch.object(table, "place", place), patch.object(table, "close"):
            table.roll()
        self.assertLess(len(tried), 5, tried[:5])

    def test_a_layout_turned_down_drops_the_order(self) -> None:
        """`a` fails once, and no layout with `a` placed first settles."""
        table = doors.Doors.__new__(doors.Doors)
        table.might = {}
        table.layout = SimpleNamespace(moved=("a", "b", "c"))
        tried = []

        def place(sources: list[str]) -> str | None:
            tried.append(sources)
            return "a" if len(tried) == 1 else None

        table.world = SimpleNamespace(random=random.Random(0), settled=lambda: tried[-1][0] != "a")
        with patch.object(table, "place", place), patch.object(table, "close"):
            table.roll()
        self.assertEqual(tried[1][0], "a")


class TestRolled(ZnxTestBase):
    options = {"shuffle_dungeon_entrances": "on"}

    def leads(self) -> dict[str, str]:
        return {d: t for t, ds in self.world.table.might.items() for d in ds}

    def test_each_door_leads_to_one_target_of_its_group(self) -> None:
        table = self.world.table
        for target, ds in table.might.items():
            self.assertEqual(len(ds), 1, target)
            (door,) = ds
            self.assertIn(target, table.layout.group(door), door)

    def test_a_ways_back_lead_where_its_door_came_from(self) -> None:
        leads = self.leads()
        for door, target in leads.items():
            if self.world.table.layout.coupled:
                self.assertEqual(leads[DOORS[target]["pair"]], DOORS[door]["pair"], door)

    def test_pins_name_each_moved_door_once(self) -> None:
        table = self.world.table
        pins = [p.split("=") for p in table.pins()]
        self.assertEqual(sorted(door for door, _ in pins), sorted(table.layout.moved))
        self.assertTrue(all(self.leads()[door] == target for door, target in pins))

    def test_no_way_is_left_open_but_the_one_each_door_takes(self) -> None:
        self.assertEqual(len(self.world.table.ways), len(self.world.table.layout.tabled()))

    def test_the_whole_pool_beats_the_seed(self) -> None:
        state = self.multiworld.get_all_state()
        self.assertTrue(state.has(VICTORY, self.player))


class TestRolledForRoom(ZnxTestBase):
    run_default_tests = False
    options = {"shuffle_dungeon_entrances": "on"}

    def test_a_layout_too_short_of_checks_rolls_again(self) -> None:
        world = type(self.world)
        with patch.object(world, "fits", side_effect=[False, False, True]) as fits:
            self.world_setup()
        self.assertEqual(fits.call_count, 3)


class TestRolledWithGanon(TestRolled):
    options = {"shuffle_dungeon_entrances": "on_ganon"}


class TestRolledOverworld(TestRolled):
    options = {"shuffle_overworld_entrances": True}


class TestRolledBosses(TestRolled):
    options = {"shuffle_boss_entrances": "on"}


class TestRolledInteriors(TestRolled):
    options = {"shuffle_interior_entrances": True}


class TestRolledGrottos(TestRolled):
    options = {"shuffle_grotto_entrances": True}


class TestRolledDecoupled(TestRolled):
    options = {
        "shuffle_dungeon_entrances": "on",
        "shuffle_overworld_entrances": True,
        "shuffle_boss_entrances": "on",
        "shuffle_interior_entrances": True,
        "shuffle_grotto_entrances": True,
        "decoupled_entrances": True,
    }


class TestRolledMixed(TestRolled):
    options = {
        "shuffle_dungeon_entrances": "on_ganon",
        "shuffle_overworld_entrances": True,
        "shuffle_boss_entrances": "on",
        "shuffle_interior_entrances": True,
        "shuffle_grotto_entrances": True,
        "mixed_entrance_pools": True,
    }
