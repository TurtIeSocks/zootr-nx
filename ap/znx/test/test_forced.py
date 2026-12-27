"""What one option turns on with it, whatever the others say: a choice's
pick, or a toggle that's on. And what one waits on before it does anything."""

from random import Random

from .. import rolled, waited
from ..exported import OPTIONS, WORLD
from . import ZnxTestBase, ap_value


class TestAdultStartOpensTheDoorAndForest(ZnxTestBase):
    """Adult forces the Door of Time and the forest open, as the app and
    our seed do, and starts Link where an adult wakes."""

    options = {"starting_age": "adult", "open_forest": False, "door_of_time": "closed"}

    def test_forced_and_started(self) -> None:
        world = self.multiworld.worlds[self.player]
        self.assertEqual(world.setting_values["open-forest"], "open")
        self.assertEqual(world.setting_values["door-of-time"], "open")
        opening = world.get_region(WORLD["opening"])
        adult = world.get_region(world.starts["adult"]["place"])
        self.assertEqual([e.connected_region for e in opening.exits], [adult])


class TestSkipCutscenesTurnsEverySkipOn(ZnxTestBase):
    options = {"skip_cutscenes": True, "skipped_cutscenes": []}

    def test_all_on(self) -> None:
        skips = next(e for e in OPTIONS if e["id"] == "skipped-cutscenes")
        values = self.multiworld.worlds[self.player].setting_values
        self.assertTrue(all(values[o["id"]] for o in skips["options"]))


class TestRutoInJabuTurnsHerTwoOn(ZnxTestBase):
    """Ruto waits inside: King Zora has moved and Jabu-Jabu's mouth is
    open, whatever their own options say."""

    options = {"ruto_in_jabu": True, "king_zora_moved": False, "jabu_open": False}

    def test_both_on(self) -> None:
        values = self.multiworld.worlds[self.player].setting_values
        self.assertTrue(values["king-zora-moved"])
        self.assertTrue(values["jabu-open"])


# Each temple with a boss key, and its place among the dungeons random key
# rings roll.
TEMPLES = {"Forest": 2, "Fire": 3, "Water": 4, "Shadow": 5, "Spirit": 6}


class TestBossKeysGoOnTheKeyRings(ZnxTestBase):
    """With key rings each temple's boss key is on its ring, so the pool
    holds no copy of it, and its chest is a check."""

    options = {"keys": "anywhere", "key_rings": ap_value("key-rings", "on"), "boss_keys": "rings"}

    def test_the_ring_opens_the_boss_door(self) -> None:
        world = self.multiworld.worlds[self.player]
        self.assertEqual(world.setting_values["boss-keys"], "rings")
        pool = world.pool()
        for temple in TEMPLES:
            self.assertEqual(pool[f"{temple} Temple Boss Key"], 0, temple)
            self.assertEqual(pool[f"{temple} Temple Key Ring"], 1, temple)


class TestBossKeysWaitForKeyRings(ZnxTestBase):
    """Without a ring to go on they stay in their chests, as Vanilla."""

    options = {"keys": "anywhere", "key_rings": ap_value("key-rings", "off"), "boss_keys": "rings"}

    def test_they_play_as_vanilla(self) -> None:
        world = self.multiworld.worlds[self.player]
        self.assertEqual(world.setting_values["boss-keys"], "vanilla")
        pool = world.pool()
        for temple in TEMPLES:
            self.assertEqual(pool[f"{temple} Temple Boss Key"], 0, temple)


class TestRandomRingsPutABossKeyOnlyOnARolledRing(ZnxTestBase):
    """Random key rings roll each dungeon: one with a ring has its boss
    key on it, and one with single keys deals the boss key by itself."""

    options = {"keys": "anywhere", "key_rings": ap_value("key-rings", "random"), "boss_keys": "rings"}

    def test_each_temple_deals_one_or_the_other(self) -> None:
        world = self.multiworld.worlds[self.player]
        pool = world.pool()
        for temple, n in TEMPLES.items():
            ring = world.setting_values[f"key-rings@{n}"] == "rings"
            self.assertEqual(pool[f"{temple} Temple Key Ring"], int(ring), temple)
            self.assertEqual(pool[f"{temple} Temple Boss Key"], int(not ring), temple)

    def test_a_waiting_pick_is_read_after_the_roll(self) -> None:
        picked = {"keys": "anywhere", "key-rings": "random", "boss-keys": "rings"}
        self.assertEqual(waited(rolled(picked, Random(1)))["boss-keys"], "rings")
        self.assertEqual(waited({**picked, "key-rings": "off"})["boss-keys"], "vanilla")

    def test_a_pick_that_waits_itself_meets_nothing(self) -> None:
        for keys in ("vanilla", "start"):
            values = waited({"keys": keys, "key-rings": "on", "boss-keys": "rings"})
            self.assertEqual((values["key-rings"], values["boss-keys"]), ("off", "vanilla"), keys)
