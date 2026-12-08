"""The doors a world rolls itself."""

import unittest

from .. import VICTORY, doors
from . import ZnxTestBase

DOORS = doors.DOORS


class TestMoved(unittest.TestCase):
    def test_on_leaves_ganons_castle_and_on_ganon_moves_it(self) -> None:
        on, every = doors.moved({doors.SETTING: "on"}), doors.moved({doors.SETTING: "on-ganon"})
        self.assertEqual(set(every), set(DOORS))
        self.assertEqual(set(every) - set(on), {d for d, row in DOORS.items() if row["ganon"]})
        self.assertEqual(doors.moved({}), [])

    def test_nothing_moved_keeps_each_doors_own_edges(self) -> None:
        own = [edge for row in DOORS.values() for edge in row["vanilla"]]
        self.assertEqual(doors.ways([]), own)


class TestRolled(ZnxTestBase):
    options = {"shuffle_dungeon_entrances": "on"}

    def test_each_door_leads_to_one_target_of_its_group(self) -> None:
        table, moved = self.world.table, doors.moved(self.world.setting_values)
        for target, ds in table.might.items():
            self.assertEqual(len(ds), 1, target)
            (door,) = ds
            self.assertEqual(DOORS[door]["into"], DOORS[target]["into"], door)
            if target not in moved:
                self.assertEqual(door, target)

    def test_a_ways_back_lead_where_its_door_came_from(self) -> None:
        leads = {d: t for t, ds in self.world.table.might.items() for d in ds}
        for door, target in leads.items():
            self.assertEqual(leads[DOORS[target]["pair"]], DOORS[door]["pair"], door)

    def test_pins_name_each_door_into_a_dungeon_once(self) -> None:
        moved = doors.moved(self.world.setting_values)
        pins = self.world.table.pins(moved, coupled=True)
        self.assertEqual(sorted(p.split("=")[0] for p in pins), sorted(d for d in moved if DOORS[d]["into"]))

    def test_no_way_is_left_open_but_the_one_each_door_takes(self) -> None:
        self.assertEqual(len(self.world.table.ways), len(DOORS))

    def test_the_whole_pool_beats_the_seed(self) -> None:
        state = self.multiworld.get_all_state()
        self.assertTrue(state.has(VICTORY, self.player))


class TestRolledWithGanon(TestRolled):
    options = {"shuffle_dungeon_entrances": "on_ganon"}
