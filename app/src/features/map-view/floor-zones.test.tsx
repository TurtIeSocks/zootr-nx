import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { FloorZone } from "@/bindings";
import { keep } from "@/features/map-view/fixture";
import { FloorZones } from "@/features/map-view/floor-zones";
import { zoneSaid } from "@/features/map-view/zone-surface";
import { useUi } from "@/stores/ui";

const square: FloorZone["rings"] = [
  [
    [0, 0],
    [0, 10],
    [10, 10],
    [10, 0],
  ],
];

const zone = (over: Partial<FloorZone>): FloorZone => ({
  room: 3,
  name: "Fake Hall",
  surface: "ground",
  area: 100,
  heights: [0, 1],
  floor: "1F",
  rings: square,
  small: false,
  ...over,
});

const ZONES = [
  zone({}),
  zone({ surface: "poison water", area: 0.4, small: true }),
  zone({ surface: "lava", floor: "B1" }),
];

vi.mock("@/bindings", () => ({
  commands: {
    mapFloorZones: () => Promise.resolve({ status: "ok", data: ZONES }),
  },
}));

afterEach(() => {
  cleanup();
  useUi.setState({ mapFloorZones: false });
});

const level = { area: "FakeKeep", age: 0 as const, floor: "1F" };

const drawn = (on: boolean) => {
  useUi.setState({ mapFloorZones: on });
  return render(
    <svg role="img" aria-label="map">
      <FloorZones area={keep()} level={level} r={1} />
    </svg>,
  );
};

test("the layer draws nothing while its box is off", () => {
  drawn(false);
  expect(document.querySelector("[data-floor-zones]")).toBeNull();
});

test("the layer draws the floor's zones by surface, a small one hatched", async () => {
  drawn(true);
  expect(
    await screen.findByRole("button", { name: "ground zone" }),
  ).toBeTruthy();
  const poison = screen.getByRole("button", { name: "poison water zone" });
  const hatch = poison.getAttribute("fill")?.match(/^url\(#(.+?)\)/)?.[1];
  // Not a pattern, which WebKit paints afresh for each of a floor's
  // hundreds of slivers.
  expect(document.getElementById(hatch ?? "")?.tagName).toBe("linearGradient");
  const ground = screen.getByRole("button", { name: "ground zone" });
  expect(ground.getAttribute("fill")).not.toContain("url(");
  expect(screen.queryByRole("button", { name: "lava zone" })).toBeNull();
});

test("a zone's card names its room, surface, size and heights", () => {
  expect(zoneSaid(zone({ small: true, area: 0.42 }))).toEqual([
    ["Room 3 Fake Hall", "ground, small", "0.4 m²", "floor y 0.0 to 1.0"],
  ]);
  expect(zoneSaid(zone({ room: null, name: null }))[0]?.[0]).toBe(
    "The map's one room",
  );
});
