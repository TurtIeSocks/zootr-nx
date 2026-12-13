import { expect, test } from "vitest";
import type { DoorRow } from "@/bindings";
import { devMap } from "@/features/map-view/dev-view";
import { pin, state } from "@/features/map-view/fixture";
import { row } from "@/routes/checks/fixture";

const door = (found: string | null): DoorRow => ({
  id: "fake-keep",
  name: "Fake Keep",
  vanilla: "Fake Keep",
  label: "Fake Keep",
  kind: "dungeon",
  found,
  behind: "fake-tower",
  pick: null,
});

test("dev mode pins every check, a row made for each the seed didn't deal", () => {
  const dealt = row("1", "Fake Field", "Near", { status: "in_logic" });
  const every = {
    spots: [
      row("1", "Fake Field", "Near").spot,
      row("9", "Fake Field", "Off").spot,
    ],
    pins: [
      pin("1", "FakeField_Child", 1, 1),
      pin("9", "FakeField_Child", 2, 2),
    ],
  };
  const dev = devMap(state({ pins: [] }), [dealt], [], every);
  expect(dev.state.pins.map((p) => p.hash)).toEqual(["1", "9"]);
  expect(dev.rows[0]).toBe(dealt);
  expect(dev.rows[1]).toMatchObject({
    spot: { hash: "9" },
    status: "unknown",
    checked: false,
  });
  expect([...dev.undealt]).toEqual(["9"]);
});

test("dev mode sees through every door, keeping one already seen", () => {
  const every = { spots: [], pins: [] };
  const unseen = devMap(state(), [], [door(null)], every);
  expect(unseen.doors[0]?.found).toBe("fake-tower");
  const seen = devMap(state(), [], [door("fake-keep")], every);
  expect(seen.doors[0]?.found).toBe("fake-keep");
});
