from test.bases import WorldTestBase

from ..exported import OPTIONS
from ..output import GAME


def ap_value(setting: str, value):
    """A setting's value as its AP option takes it: a toggle's or a
    number's as is, a choice's option by its AP name, a set's ids
    as labels."""
    entry = next(e for e in OPTIONS if e["id"] == setting)
    if entry["kind"] == "set":
        return [o["label"] for o in entry["options"] if o["id"] in value]
    if entry["kind"] in ("toggle", "number"):
        return value
    return next(o["name"] for o in entry["options"] if o["id"] == value)


class ZnxTestBase(WorldTestBase):
    """AP's default tests, run on one world a class rather than one a test:
    each test builds its world again, and these classes number hundreds."""

    game = GAME
    test_all_state_can_reach_everything = None
    test_empty_state_can_reach_something = None
    test_fill = None

    def test_defaults(self) -> None:
        if not self.run_default_tests:
            return
        with self.subTest("pool fills the checks"):
            self.pool_fills_the_checks()
        with self.subTest("empty state"):
            WorldTestBase.test_empty_state_can_reach_something(self)
        state = self.multiworld.state
        with self.subTest("all state"):
            WorldTestBase.test_all_state_can_reach_everything(self)
        self.multiworld.state = state
        # Last: the fill takes the pool.
        with self.subTest("fill"):
            WorldTestBase.test_fill(self)

    def pool_fills_the_checks(self) -> None:
        """Every option's checks and pool grow together, one item a check."""
        checks = [loc for loc in self.multiworld.get_locations(self.player) if loc.address is not None]
        items = [item for item in self.multiworld.itempool if item.player == self.player]
        # A map or compass a pick pins was placed before the main fill.
        items += self.world.get_pre_fill_items()
        self.assertEqual(len(items), len(checks))
