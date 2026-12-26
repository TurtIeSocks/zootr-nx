"""Triforce Hunt: the pool holds the pieces the player asks for, and the
seed is won with as many as they say Link needs."""

import unittest

from BaseClasses import CollectionState
from Options import OptionError

from .. import VICTORY
from ..hunt import HUNT, NEEDED, TOTAL, WIN, check
from ..pool import NEEDS_ROOM, counted, traded
from ..rules import fold
from . import ZnxTestBase

PIECE = "Triforce Piece"


class TestAHuntDealsItsPieces(ZnxTestBase):
    options = {"win_condition": "triforce_hunt", "triforce_pieces": 12, "triforce_pieces_needed": 7}

    def test_as_many_as_asked(self) -> None:
        self.assertEqual(self.world.pool()[PIECE], 12)
        self.assertTrue(self.world.create_item(PIECE).advancement)

    def test_won_with_the_needed_pieces_alone(self) -> None:
        state = CollectionState(self.multiworld)
        for held in range(1, 8):
            state.collect(self.world.create_item(PIECE), True)
            state.sweep_for_advancements()
            self.assertEqual(state.has(VICTORY, self.player), held == 7, held)


class TestNoHuntDealsNone(ZnxTestBase):
    """The numbers do nothing while Ganon is the win."""

    options = {"triforce_pieces": 12, "triforce_pieces_needed": 13}

    def test_ganon_is_the_win(self) -> None:
        self.assertNotIn(PIECE, self.world.pool())
        state = CollectionState(self.multiworld)
        for _ in range(13):
            state.collect(self.world.create_item(PIECE), True)
        state.sweep_for_advancements()
        self.assertFalse(state.has(VICTORY, self.player))


class TestAHuntThatCantBeWonIsRefused(unittest.TestCase):
    def test_more_needed_than_the_pool_holds(self) -> None:
        with self.assertRaisesRegex(OptionError, "needs 11 pieces, but the pool holds only 10"):
            check({WIN: HUNT, TOTAL: 10, NEEDED: 11})
        check({WIN: HUNT, TOTAL: 10, NEEDED: 10})
        check({WIN: "defeat-ganon", TOTAL: 10, NEEDED: 11})

    def test_no_room_names_the_pieces_once(self) -> None:
        with self.assertRaises(OptionError) as refused:
            traded([{"item": PIECE, "count": 40, "added": True}])
        self.assertEqual(str(refused.exception), f"no junk left in the pool for 40 × {PIECE}: {NEEDS_ROOM}")


class TestACountIsASettingsValue(unittest.TestCase):
    def test_in_a_row_and_a_rule(self) -> None:
        rows = [{"item": PIECE, "count": 0, "adds": [{"count": TOTAL, "when": True}]}]
        self.assertEqual([row["count"] for row in counted(rows, lambda _: True, {TOTAL: 9})], [9])
        self.assertEqual(counted(rows, lambda _: False, {TOTAL: 9}), [])
        self.assertEqual(fold({"items": [PIECE], "count": NEEDED}, {NEEDED: 4}), {"items": [PIECE], "count": 4})
