"""What one option turns on with it, whatever the others say: a choice's
pick, or a toggle that's on."""

from ..exported import OPTIONS, WORLD
from . import ZnxTestBase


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
