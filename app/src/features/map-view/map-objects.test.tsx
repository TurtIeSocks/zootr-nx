import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { MapObject } from "@/bindings";
import { keep } from "@/features/map-view/fixture";
import { MapObjects } from "@/features/map-view/map-objects";
import { objectSaid } from "@/features/map-view/object-kind";
import { useUi } from "@/stores/ui";

const object = (over: Partial<MapObject>): MapObject => ({
  kind: "chest",
  name: "Obj_FakeChest_A_01",
  label: null,
  at: [1, 2, 3],
  room: 3,
  surface: "ground",
  floor: "1F",
  ...over,
});

const OBJECTS = [
  object({}),
  object({ kind: "enemy", name: "Enemy_FakeBat" }),
  object({ kind: "torch", floor: "B1" }),
];

vi.mock("@/bindings", () => ({
  commands: {
    mapObjects: () => Promise.resolve({ status: "ok", data: OBJECTS }),
  },
}));

afterEach(() => {
  cleanup();
  useUi.setState({ mapObjects: false });
});

const level = { area: "FakeKeep", age: 0 as const, floor: "1F" };

const drawn = (on: boolean) => {
  useUi.setState({ mapObjects: on });
  return render(
    <svg role="img" aria-label="map">
      <MapObjects area={keep()} level={level} r={1} />
    </svg>,
  );
};

test("the layer draws nothing while its box is off", () => {
  drawn(false);
  expect(document.querySelector("[data-objects]")).toBeNull();
});

test("the layer draws the floor's objects, an enemy as a diamond", async () => {
  drawn(true);
  const chest = await screen.findByRole("button", { name: "chest object" });
  expect(chest.querySelector("circle")).toBeTruthy();
  const enemy = screen.getByRole("button", { name: "enemy object" });
  expect(enemy.querySelector("rect")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "torch object" })).toBeNull();
});

test("an object's card names its kind, actor, room and floor", () => {
  expect(objectSaid(object({ label: "Fake_001" }))).toEqual([
    ["chest", "Obj_FakeChest_A_01 (Fake_001)", "Room 3", "on ground", "y 2.0"],
  ]);
  expect(objectSaid(object({ room: null, surface: null }))[0]).toContain(
    "on no floor zone",
  );
});
