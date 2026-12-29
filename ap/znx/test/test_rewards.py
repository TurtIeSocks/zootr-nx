import unittest

from BaseClasses import ItemClassification, LocationProgressType

from ..exported import WORLD
from . import ZnxTestBase

REWARDS = WORLD["rewards"]
GIVERS, NINTH, POCKET = REWARDS["givers"], REWARDS["ninth"], REWARDS["pocket"]
NINE = set(REWARDS["items"])
SEEDS = range(5)


class RewardsTestBase(ZnxTestBase):
    """Worlds with rewards to place, each test over a few seeds."""

    run_default_tests = False

    def held(self) -> dict:
        """The reward each check holds before the main fill."""
        return {
            location.name: location.item.name
            for location in self.multiworld.get_locations(self.player)
            if location.item and location.item.name in NINE
        }

    def waiting(self) -> list:
        """The rewards the main fill still has to place."""
        return [item.name for item in self.multiworld.itempool if item.name in NINE]

    def worlds(self):
        """The world of each seed, built one after the other."""
        for seed in SEEDS:
            self.world_setup(seed)
            yield seed

    def assert_dealt_once(self) -> None:
        self.assertEqual(sorted([*self.held().values(), *self.waiting()]), sorted(NINE))


class TestTheExportNamesTheRewards(unittest.TestCase):
    def test_nine_and_their_picks(self) -> None:
        self.assertEqual((len(NINE), len(GIVERS)), (9, 9))
        self.assertIn(NINTH, GIVERS)
        picks = {pick: set(items) for pick, items in REWARDS["picks"].items()}
        self.assertEqual(picks["stone-or-medallion"], NINE)
        self.assertEqual((len(picks["stone"]), len(picks["medallion"])), (3, 6))
        self.assertEqual(picks["stone"] | picks["medallion"], NINE)


class TestBosses(RewardsTestBase):
    options = {"dungeon_rewards": "bosses"}

    def test_the_nine_on_their_givers(self) -> None:
        first = set()
        for seed in self.worlds():
            with self.subTest(seed=seed):
                self.assertEqual(set(self.held()), set(GIVERS))
                self.assert_dealt_once()
                first.add(self.held()[GIVERS[0]])
        self.assertGreater(len(first), 1, "every seed deals the same")


class TestBossesWithMapsInTheirDungeons(TestBosses):
    """A map or compass never takes a boss's check first."""

    options = {"dungeon_rewards": "bosses", "maps_compasses": "own_dungeon", "door_of_time": "closed"}


class TestBossesWithADungeonPastTheBridge(RewardsTestBase):
    """The doors never lead a boss past a bridge that waits on all nine:
    his own would be one of them."""

    options = {
        "dungeon_rewards": "bosses",
        "shuffle_dungeon_entrances": "on_ganon",
        "rainbow_bridge": "stones_and_medallions",
    }

    def test_each_boss_link_reaches_holds_one(self) -> None:
        for seed in self.worlds():
            with self.subTest(seed=seed):
                places = map(self.world.get_location, GIVERS)
                reached = {p.name for p in places if p.progress_type != LocationProgressType.EXCLUDED}
                self.assertEqual(set(self.held()), reached)
                self.assert_dealt_once()

    def test_the_deal_the_doors_were_proven_by_is_laid(self) -> None:
        for seed in self.worlds():
            with self.subTest(seed=seed):
                self.assertTrue(self.world.dealt_rewards)
                self.assertEqual({p.name: i.name for p, i in self.world.dealt_rewards}, self.held())


class TestBossesAndAPocketOfAnything(TestBosses):
    options = {"dungeon_rewards": "bosses", "links_pocket": "anything"}

    def test_the_pocket_is_left_to_the_fill(self) -> None:
        self.assertIsNone(self.world.get_location(POCKET).item)


class PocketTakes:
    """The pocket holds a reward of its pick's kind, and Rauru any item."""

    pick = ""

    def test_the_pocket_and_the_bosses(self) -> None:
        self.options = {"dungeon_rewards": "bosses", "links_pocket": self.pick.replace("-", "_")}
        for seed in self.worlds():
            with self.subTest(seed=seed):
                held = self.held()
                self.assertIn(held[POCKET], REWARDS["picks"][self.pick])
                self.assertEqual(set(held), {POCKET, *GIVERS} - {NINTH})
                self.assert_dealt_once()

    def test_the_pocket_and_anywhere(self) -> None:
        self.options = {"dungeon_rewards": "anywhere", "links_pocket": self.pick.replace("-", "_")}
        for seed in self.worlds():
            with self.subTest(seed=seed):
                held = self.held()
                self.assertIn(held.pop(POCKET), REWARDS["picks"][self.pick])
                self.assertEqual(held, {})
                self.assert_dealt_once()

    def test_it_waits_on_the_rewards(self) -> None:
        self.options = {"dungeon_rewards": "vanilla", "links_pocket": self.pick.replace("-", "_")}
        self.world_setup(1)
        names = {location.name for location in self.multiworld.get_locations(self.player)}
        self.assertNotIn(POCKET, names)
        self.assertEqual(self.waiting(), [])


class TestPocketTakesAStoneOrMedallion(PocketTakes, RewardsTestBase):
    pick = "stone-or-medallion"


class TestPocketTakesAStone(PocketTakes, RewardsTestBase):
    pick = "stone"


class TestPocketTakesAMedallion(PocketTakes, RewardsTestBase):
    pick = "medallion"


class PlayersOwnCalls(RewardsTestBase):
    """The base for a world whose player filled, excluded or started with
    something before the rewards are placed, as AP does ahead of `pre_fill`."""

    auto_construct = False

    def before(self, call) -> None:
        """Build the world and run `call` right before `pre_fill`."""
        place = self.game_world().pre_fill

        def pre_fill(world) -> None:
            call(world)
            place(world)

        self.game_world().pre_fill = pre_fill
        self.addCleanup(setattr, self.game_world(), "pre_fill", place)
        self.world_setup(3)

    @staticmethod
    def game_world():
        from .. import ZnxWorld

        return ZnxWorld


class TestPlayersCallsWinOverBosses(PlayersOwnCalls):
    options = {"dungeon_rewards": "bosses", "links_pocket": "stone_or_medallion"}

    def test_an_excluded_boss_sends_its_reward_anywhere(self) -> None:
        def exclude(world) -> None:
            world.get_location(GIVERS[0]).progress_type = LocationProgressType.EXCLUDED

        self.before(exclude)
        self.assertNotIn(GIVERS[0], self.held())
        self.assertEqual(len(self.waiting()), 1)
        self.assert_dealt_once()

    def test_an_excluded_pocket_leaves_rauru_the_ninth(self) -> None:
        def exclude(world) -> None:
            world.get_location(POCKET).progress_type = LocationProgressType.EXCLUDED

        self.before(exclude)
        self.assertEqual(set(self.held()), set(GIVERS))

    def test_a_filled_boss_keeps_its_item(self) -> None:
        def fill(world) -> None:
            item = next(i for i in world.multiworld.itempool if i.classification == ItemClassification.filler)
            world.multiworld.itempool.remove(item)
            world.get_location(GIVERS[0]).place_locked_item(item)

        self.before(fill)
        self.assertNotIn(self.world.get_location(GIVERS[0]).item.name, NINE)
        self.assertEqual(len(self.waiting()), 1)

    def test_one_started_with_leaves_a_check_to_the_fill(self) -> None:
        def start(world) -> None:
            pool = world.multiworld.itempool
            pool.remove(next(i for i in pool if i.name in NINE))
            pool.append(world.create_filler())

        self.before(start)
        self.assertEqual(len(self.held()), 8)
        self.assertEqual(self.waiting(), [])

    def test_a_reward_kept_out_of_this_world_stays_in_the_pool(self) -> None:
        away = REWARDS["items"][0]

        def non_local(world) -> None:
            for location in world.get_locations():
                rule = location.item_rule
                location.item_rule = lambda item, rule=rule: item.name != away and rule(item)

        self.before(non_local)
        self.assertEqual(self.waiting(), [away])
        self.assertEqual(len(self.held()), 8)
