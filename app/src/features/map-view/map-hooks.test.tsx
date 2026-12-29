import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { MapHook, MapReach } from "@/bindings";
import { keep } from "@/features/map-view/fixture";
import { hookSaid } from "@/features/map-view/hook-said";
import { MapHooks } from "@/features/map-view/map-hooks";
import { useUi } from "@/stores/ui";
import { DebugMap } from "@/test/debug-map";

const SQUARE: [number, number][] = [
  [0, 0],
  [0, 4],
  [4, 4],
  [4, 0],
];

const reach = (weapon: string, range: number, zones: number): MapReach => ({
  weapon,
  range,
  zones,
  parts: [
    { floor: "1F", rings: [SQUARE] },
    { floor: "B1", rings: [SQUARE] },
  ],
});

const hook = (over: Partial<MapHook>): MapHook => ({
  name: "Obj_FakeTarget_A_01",
  hash: "5",
  label: null,
  at: [1, 2, 3],
  floor: "1F",
  lands: "ground in Fake Hall",
  reach: [reach("hookshot", 11.4, 1), reach("longshot", 21.4, 3)],
  ...over,
});

const HOOKS = [hook({}), hook({ floor: "B1" })];

/** Two checks that come back, the one of them fetched from a zone. */
const PICKUPS = ["77", "78"].map((hash) =>
  hook({
    name: `Fake Perch ${hash}`,
    hash,
    lands: null,
    reach: [reach("fetch", 8.5, 0), reach("longshot", 17, 2)],
  }),
);
const rooms = vi.hoisted(() => ({ fetched: false }));

vi.mock("@/bindings", () => ({
  commands: {
    mapHooks: () => Promise.resolve({ status: "ok", data: HOOKS }),
    mapPickups: () => Promise.resolve({ status: "ok", data: PICKUPS }),
    devMapRooms: async () => {
      const rules = rooms.fetched ? [{ hash: "77", fetched: true }] : [];
      return { status: "ok", data: { rooms: [{ rules }], links: [] } };
    },
  },
}));

afterEach(() => {
  cleanup();
  useUi.setState({ mapHooks: false });
});

const level = { area: "FakeKeep", age: 0 as const, floor: "1F" };

const drawn = (on: boolean, debug = true, version = 0) => {
  useUi.setState({ mapHooks: on });
  return render(
    <DebugMap on={debug} version={version}>
      <MapHooks area={keep()} level={level} r={1} />
    </DebugMap>,
  );
};

test("the layer draws nothing while its box or debug is off", () => {
  drawn(false);
  expect(document.querySelector("[data-hooks]")).toBeNull();
  cleanup();
  drawn(true, false);
  expect(document.querySelector("[data-hooks]")).toBeNull();
});

test("the layer rings the floor's targets over their Hookshot floor", async () => {
  drawn(true);
  const target = await screen.findByRole("button", { name: "hookshot target" });
  expect(target.querySelector("circle")).toBeTruthy();
  // The other floor's target draws its reach here, but no ring.
  expect(
    screen.getAllByRole("button", { name: "hookshot target" }),
  ).toHaveLength(1);
  const reaches = document.querySelectorAll("[data-hook] > path");
  expect(reaches).toHaveLength(2);
  // Only the shown floor's part, and only the Hookshot's while unhovered.
  expect(reaches[0]?.getAttribute("d")).toBe("M0 0L0 4L4 4L4 0Z");
  expect(reaches[0]?.getAttribute("fill-opacity")).toBe("0.1");
});

test("a target's card names it, where it lands and each weapon's zones", () => {
  expect(hookSaid(hook({ label: "Fake_001" }))).toEqual([
    [
      "Obj_FakeTarget_A_01 (Fake_001)",
      "lands on ground in Fake Hall",
      "hookshot (11.4 m): 1 zone",
      "longshot (21.4 m): 3 zones",
    ],
  ]);
  expect(hookSaid(hook({ lands: null }))[0]?.[1]).toBe("lands on no floor");
});

test("a check fetched from a zone shows beside the targets, and no other pickup", async () => {
  rooms.fetched = true;
  drawn(true, true, 1);
  const check = await screen.findByRole("button", {
    name: "Fake Perch 77, fetched",
  });
  expect(check.querySelector("circle")).toBeTruthy();
  expect(screen.queryByRole("button", { name: /Perch 78/ })).toBeNull();
  const said = PICKUPS[0] && hookSaid(PICKUPS[0], true)[0];
  expect(said?.slice(1)).toEqual([
    "comes back to Link",
    "fetch (8.5 m): 0 zones",
    "longshot (17.0 m): 2 zones",
  ]);
});
