import { expect, test } from "vitest";
import type { DoorRow } from "@/bindings";
import { devMap, drawMap } from "@/features/map-view/dev-view";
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

test("with no pins loaded, the map is the seed's, its view carrying the error", () => {
  const seeded = state({ pins: [pin("1", "FakeField_Child", 1, 1)] });
  const dealt = row("1", "Fake Field", "Near");
  const drawn = drawMap(true, seeded, [dealt], [], null, {
    error: "no pins",
  });
  expect(drawn.state).toBe(seeded);
  expect(drawn.all).toEqual([dealt]);
  expect(drawn.error).toBe("no pins");
  expect(drawn.view).toMatchObject({ on: true });
  expect([...drawn.view.pinned]).toEqual(["1"]);
  expect([...drawn.view.undealt]).toEqual([]);
});

test("with pins loaded, the map is dev mode's, its view naming what's undealt", () => {
  const every = {
    spots: [row("9", "Fake Field", "Off").spot],
    pins: [pin("9", "FakeField_Child", 2, 2)],
  };
  const drawn = drawMap(true, state(), [], [], every, {});
  expect(drawn.state.pins.map((p) => p.hash)).toEqual(["9"]);
  expect([...drawn.view.undealt]).toEqual(["9"]);
  expect([...drawn.view.pinned]).toEqual(["9"]);
  expect(drawn.error).toBeUndefined();
});
