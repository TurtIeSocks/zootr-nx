"""Each priced check's price, rolled by the world as the app rolls it,
and carried in the seed file."""

import random
import unittest

from .. import prices
from ..exported import OPTIONS
from ..prices import SALES, TIERS, price, tier
from . import ZnxTestBase
from .test_output import apznx

DEFAULTS = {entry["id"]: entry["default"] for entry in OPTIONS}


def drawn(seller: str, **parts) -> list[int]:
    """A thousand prices `seller` asks with `parts` set, a vanilla of 35."""
    values = {**DEFAULTS, **{f"{seller}-{k.replace('_', '-')}": v for k, v in parts.items()}}
    rng = random.Random(7)
    return [price(values, seller, 35, rng) for _ in range(1000)]


class TestDraw(unittest.TestCase):
    def test_each_mode_asks_in_its_range(self) -> None:
        for seller in ("shop", "scrub", "merchant", "great-fairy"):
            with self.subTest(seller=seller):
                self.assertEqual(set(drawn(seller, prices="vanilla")), {35})
                self.assertEqual(set(drawn(seller, prices="fixed", price_fixed=40)), {40})
                cheap = drawn(seller, prices="cheap-balanced")
                self.assertTrue(all(0 <= p <= 95 and p % 5 == 0 for p in cheap))
                balanced = drawn(seller, prices="balanced")
                self.assertTrue(all(5 <= p <= 300 and p % 5 == 0 for p in balanced))
                # Most of them cheap.
                self.assertGreater(sum(p <= 100 for p in balanced), 500)
                ranged = drawn(seller, prices="range", price_low=150, price_high=50)
                self.assertEqual(set(ranged), set(range(50, 151, 5)))

    def test_by_wallet_asks_in_the_tiers_it_weighs(self) -> None:
        weights = {f"price_weight_{w}": 0 for w in prices.WEIGHTS}
        giant = drawn("shop", prices="by-wallet", **{**weights, "price_weight_giant": 1})
        self.assertEqual({tier(p) for p in giant}, {3})
        # Weighing none, any price a wallet holds.
        anything = drawn("shop", prices="by-wallet", **weights)
        self.assertEqual({tier(p) for p in anything}, {0, 1, 2, 3})

    def test_affordable_asks_its_tier_s_lowest(self) -> None:
        cheap = drawn("scrub", prices="balanced", prices_affordable=True)
        self.assertTrue(set(cheap) <= {low for low, _ in TIERS})
        self.assertGreater(len(set(cheap)), 1)

    def test_each_price_s_word_names_its_tier(self) -> None:
        self.assertEqual(prices.words({"7": 0, "8": 200, "9": 205}), {"price@7": 0, "price@8": 1, "price@9": 2})


class TestPricesByWallet(ZnxTestBase):
    options = {"shopsanity": True, "shop_prices": "by_wallet", "scrub_prices": "balanced"}

    def test_the_seed_file_carries_every_price_the_rules_read(self) -> None:
        _, seed, _ = apznx(self)
        carried = seed["rolls"]["prices"]
        self.assertEqual(set(carried), set(SALES))
        for hash_, rupees in carried.items():
            self.assertEqual(self.world.words[f"price@{hash_}"], tier(rupees))


class TestGreatFairiesPastEveryWallet(ZnxTestBase):
    """With gifts off no wallet is in the pool, and the only Din's Fire is
    a Great Fairy's: at half of all rolls she asks more than Link can hold."""

    options = {"great_fairy_prices": "by_wallet", "npc_gifts": False}
    run_default_tests = False
    auto_construct = False

    def test_prices_no_wallet_pays_roll_again(self) -> None:
        for seed in range(8):
            with self.subTest(seed=seed):
                self.world_setup(seed)
                self.assertTrue(self.world.beaten())

    def test_a_set_price_stays(self) -> None:
        self.assertFalse(prices.rolls({f"{s['seller']}-prices": "fixed" for s in SALES.values()}))
