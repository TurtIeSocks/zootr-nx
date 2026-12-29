import {
  act,
  cleanup,
  fireEvent,
  render,
  renderHook,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { DevHalves, DevLogic, DevRoom } from "@/bindings";
import { TooltipProvider } from "@/components/ui/tooltip";
import { OFF } from "@/features/map-view/dev-view";
import { keep, state } from "@/features/map-view/fixture";
import { openPen } from "@/features/map-view/outline-draft";
import { OutlinedZones } from "@/features/map-view/outlined-zones";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { ZoneBar } from "@/features/map-view/room-card/zone-bar";
import { roomKey } from "@/features/map-view/rooms-data";
import { SplitHint } from "@/features/map-view/split-hint";
import { halfName } from "@/features/map-view/split-tool";
import { useEditKeys } from "@/features/map-view/use-edit-keys";
import type { Box } from "@/lib/map/levels";
import { toast, toasts } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";
import { on3dMap } from "@/test/both-maps";
import { found, press } from "@/test/map-points";
import { OnMap } from "@/test/on-map";
import { SplitLayer } from "./split-layer";

const calls = vi.hoisted(() => ({
  rooms: vi.fn(),
  halves: vi.fn(),
  cut: vi.fn(),
  undo: vi.fn(),
  remove: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: {
    devMapRooms: calls.rooms,
    devHalves: calls.halves,
    devCut: calls.cut,
    devUndo: calls.undo,
    devDeleteZone: calls.remove,
  },
}));

const ok = (data: unknown) => ({ status: "ok", data });

const box = (x: number, wide: number) => [
  [
    [x, 0],
    [x + wide, 0],
    [x + wide, 40],
    [x, 40],
  ],
];

const zone = (part: string, x: number, name: string) =>
  ({
    room: 3,
    part,
    part_name: name,
    leaf: "fake-room",
    outline: box(x, 40),
    heights: [[1, 1, 1, 1]],
    height: 1,
    floor: "1F",
    label: [x + 20, 20],
    checks: [],
    exits: [],
    drawn: true,
    both_ages: null,
  }) as unknown as DevRoom;

const BANK = zone("b", 0, "Fake Bank");
const ZONES = [BANK, zone("c", 50, "Fake Bank 2")];
const level = { area: "FakeKeep", age: 0 as const, floor: "1F" };
const key = (part: string) => roomKey({ map: "FakeKeep", room: 3, part });

const TWO: DevHalves = {
  refused: null,
  halves: [box(0, 30), box(30, 10)].map((rings) => ({
    rings: rings as [number, number][][],
    heights: [[1, 1, 1, 1]],
  })),
};

let version = 1200;

/** The map with the bank's card beside it, its line started. */
async function start() {
  version += 1;
  useUi.setPath("mapThree", true);
  const dev = { ...OFF, on: true, logic: { version } as DevLogic };
  const panel = createPanel({ state: state(), level, dev });
  const frame: Box = [0, 0, 200, 200];
  const where = { area: keep(), level, frame, r: 1 };
  render(
    <PanelContext value={panel}>
      <TooltipProvider>
        <ZoneBar map="FakeKeep" room={BANK} rooms={ZONES} />
      </TooltipProvider>
      <SplitHint />
      <OnMap>
        <OutlinedZones {...where} />
        <SplitLayer {...where} />
      </OnMap>
    </PanelContext>,
  );
  renderHook(() => useEditKeys(true), {
    wrapper: ({ children }) => (
      <PanelContext value={panel}>{children}</PanelContext>
    ),
  });
  await act(async () => {});
  fireEvent.click(screen.getByRole("button", { name: "Split" }));
}

/** Clicks the ground at `x`, `z`. */
async function click(x: number, z: number, detail = 1) {
  const at = { clientX: x, clientY: z, detail };
  fireEvent.click(found("[data-split-surface]"), at);
  await act(async () => {});
}

const hint = () => screen.getByRole("status").textContent;
const halves = () => document.querySelectorAll("[data-half]").length;
const points = () => document.querySelectorAll("[data-split-point]").length;
const line = (...at: [number, number][]) => ({
  map: "FakeKeep",
  leaf: "fake-room",
  zone: "b",
  line: at,
});

beforeEach(() => {
  calls.rooms.mockResolvedValue(ok({ rooms: ZONES, links: [] }));
  calls.halves.mockResolvedValue(ok(TWO));
  const none = { checks: 0, switches: 0, exits: 0 };
  calls.cut.mockImplementation(async () =>
    ok({
      zone: "d",
      sorted: {
        joined: none,
        left: none,
        unplaced: [],
        floorless: [],
        edit: 7,
        version,
      },
    }),
  );
  calls.undo.mockImplementation(async () =>
    ok({ edit: 7, what: "split", version }),
  );
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  vi.unstubAllGlobals();
  for (const t of toasts()) toast.dismiss(t.id);
  useChecks.setState({ picked: null });
  useShell.setPath("pages", undefined);
});

on3dMap(() => {
  test("a line clicked across a zone shows both halves, and Enter saves them", async () => {
    await start();
    expect(hint()).toContain("Click points");
    await click(30, 0);
    expect(calls.halves).not.toHaveBeenCalled();
    await click(30, 40);
    expect(calls.halves.mock.calls).toEqual([[line([30, 0], [30, 40])]]);
    expect([halves(), points()]).toEqual([2, 2]);
    expect(hint()).toContain("Enter splits it");
    // With the button still focused, Enter is the line's.
    const split = screen.getByRole("button", { name: "Split" });
    fireEvent.keyDown(split, { key: "Enter" });
    await waitFor(() => expect(useChecks.getState().picked).toBe(key("d")));
    // The name after the one the map has.
    expect(calls.cut.mock.calls).toEqual([
      [line([30, 0], [30, 40]), "Fake Bank 3"],
    ]);
    expect(useShell.getState().pages?.naming).toBe(key("d"));
    expect(useShell.getState().pages?.split).toBeUndefined();
    expect(toasts()[0]?.text).toBe("Fake Bank 3 split off Fake Bank");
    // Undone, the zone it was opens.
    press();
    await waitFor(() => expect(useChecks.getState().picked).toBe(key("b")));
  });

  test("a double-click saves it, by the points clicked before", async () => {
    await start();
    await click(30, 0);
    await click(30, 40);
    await click(30, 40, 2);
    expect(calls.cut.mock.calls[0]?.[0]).toEqual(line([30, 0], [30, 40]));
  });

  test("⌘Z takes back a point, and Escape drops the line", async () => {
    await start();
    await click(30, 0);
    await click(30, 40);
    press();
    await act(async () => {});
    expect([halves(), points()]).toEqual([0, 1]);
    press();
    press();
    expect(points()).toBe(0);
    fireEvent.keyDown(window, { key: "Backspace" });
    expect(calls.remove).not.toHaveBeenCalled();
    expect(calls.undo).not.toHaveBeenCalled();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(document.querySelector("[data-split]")).toBeNull();
    expect(calls.cut).not.toHaveBeenCalled();
  });

  test("a line that makes no two says why, and one refused is kept", async () => {
    const refused = "The line cuts the zone in 3 pieces, not 2";
    calls.halves.mockResolvedValue(ok({ refused, halves: [] }));
    calls.cut.mockResolvedValue({ status: "error", error: refused });
    await start();
    await click(30, 0);
    await click(30, 40);
    expect(hint()).toContain(refused);
    expect(halves()).toBe(0);
    fireEvent.keyDown(window, { key: "Enter" });
    await waitFor(() => expect(toasts()[0]?.text).toContain(refused));
    expect(points()).toBe(2);
  });

  test("another tool puts it away", async () => {
    await start();
    await click(30, 0);
    act(openPen);
    expect(document.querySelector("[data-split]")).toBeNull();
  });
});

test.each([
  ["Fake Bank", "Fake Bank 3"],
  ["Fake Bank 2", "Fake Bank 3"],
  ["Fake Pool", "Fake Pool 2"],
  ["New Zone 5", "New Zone 6"],
])("half of %s is %s", (name, half) => {
  expect(halfName(name, ZONES)).toBe(half);
});
