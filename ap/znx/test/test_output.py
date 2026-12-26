"""A generated seed's `.apznx`: a placement for every check, the settings
as our settings JSON, and the start inventory."""

import json
import os
import tempfile
import zipfile

from Fill import distribute_items_restrictive
from worlds.AutoWorld import call_all

from ..exported import COMPAT, ITEM_NAME_TO_ID, OPTIONS, WORLD
from . import ZnxTestBase


def apznx(test: ZnxTestBase) -> tuple[dict, dict, dict]:
    """The test's world filled and written: its manifest, seed and
    placements."""
    distribute_items_restrictive(test.multiworld)
    call_all(test.multiworld, "post_fill")
    call_all(test.multiworld, "pre_output")
    with tempfile.TemporaryDirectory() as out:
        test.world.generate_output(out)
        [name] = os.listdir(out)
        test.assertTrue(name.endswith(".apznx"))
        with zipfile.ZipFile(os.path.join(out, name)) as zf:
            files = ("archipelago.json", "seed.json", "placements.json")
            manifest, seed, placements = (json.loads(zf.read(f)) for f in files)
    return manifest, seed, placements


class TestOutput(ZnxTestBase):
    options = {"open_forest": True, "chest_size": "small", "death_link": True}

    def test_apznx(self) -> None:
        # Generate.py's Main hands out the start inventory, which the test
        # base skips.
        self.multiworld.push_precollected(self.world.create_item("Boomerang"))
        manifest, seed, placements = apznx(self)
        self.assertEqual(manifest["game"], self.game)
        self.assertEqual(manifest["compat"], COMPAT)
        self.assertEqual(self.world.fill_slot_data()["compat"], COMPAT)
        self.assertEqual(set(placements), {check["hash"] for check in WORLD["checks"] if self.world.holds(check)})
        self.assertTrue(all("own" in p for p in placements.values()))
        ids = set()
        for entry in OPTIONS:
            # A set's settings are the ones it lists.
            ids |= {o["id"] for o in entry["options"]} if entry["kind"] == "set" else {entry["id"]}
            # A split option's parts, each a word of its own.
            for o in entry.get("options", []) if entry["kind"] == "choice" else []:
                ids |= {f"{entry['id']}@{n}" for n in range(1, o["parts"]["count"] + 1)} if "parts" in o else set()
        self.assertEqual(set(seed["settings"]), ids)
        self.assertEqual(seed["settings"]["open-forest"], "open")
        self.assertEqual(seed["settings"]["chest-size"], "small")
        self.assertEqual(seed["start"], [ITEM_NAME_TO_ID["Boomerang"]])
        self.assertIs(seed["death_link"], True)
        self.assertEqual(seed["players"], {str(self.player): self.multiworld.player_name[self.player]})
        self.assertNotIn("hints", seed)
        self.assertNotIn("dedicated", seed)


class TestFillerIsInTheDeal(ZnxTestBase):
    """Start inventory from the pool puts filler in its place: one these
    options' pool holds, or our client can't give it."""

    def test_filler_is_held(self) -> None:
        world = self.multiworld.worlds[self.player]
        held = set(world.pool())
        self.assertIn(world.get_filler_item_name(), held)
