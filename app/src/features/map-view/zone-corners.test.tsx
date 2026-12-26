import {
  act,
  cleanup,
  fireEvent,
  render,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { DevLogic, DevRoom } from "@/bindings";
import { OFF } from "@/features/map-view/dev-view";
import { keep, state } from "@/features/map-view/fixture";
import { startOutline } from "@/features/map-view/outline-draft";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { roomKey } from "@/features/map-view/rooms-data";
import { ZoneCorners } from "@/features/map-view/zone-corners";
import type { Rings } from "@/lib/map/rings";
import { toast, toasts } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";

const calls = vi.hoisted(() => ({
  rooms: vi.fn(),
  save: vi.fn(),
  undo: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: {
    devMapRooms: calls.rooms,
    devOutlineZone: calls.save,
    devUndo: calls.undo,
  },
}));

const SQUARE: Rings = [
  [
    [0, 0],
    [4, 0],
    [4, 4],
    [0, 4],
  ],
];

const TRIANGLE: Rings = [(SQUARE[0] ?? []).slice(0, 3)];

const LEAF = "dungeons/fake-keep/room-03";

/** A zone of the keep's room 3, outlined on `floor`. */
const zone = (outline: Rings, more: Partial<DevRoom> = {}) =>
  ({
    room: 3,
    part: "b",
    leaf: LEAF,
    // Its own copy, as each read of the map gives.
    outline: structuredClone(outline),
    floor: "1F",
    label: [2, 2],
    drawn: true,
    ...more,
  }) as DevRoom;

const ok = (data: unknown) => ({ status: "ok", data });
const moved = (checks: number) => ({ checks, switches: 0, exits: 0 });

/** The map's version, new for each test: rooms are read once for each. */
let version = 100;
const logic = () => ({ version: ++version }) as DevLogic;

const level = { area: "FakeKeep", age: 0 as const, floor: "1F" };

/** The keep with the zone's card open, once its rooms are read. */
async function show(on = true) {
  const panel = createPanel({
    state: state(),
    level,
    dev: { ...OFF, on, logic: logic() },
  });
  render(
    <PanelContext value={panel}>
      <svg role="img" aria-label="map">
        <ZoneCorners
          area={keep()}
          level={level}
          frame={[0, 0, 100, 100]}
          r={1}
        />
      </svg>
    </PanelContext>,
  );
  await act(() => new Promise<void>((done) => setTimeout(done)));
  return panel;
}

const corners = () => [...document.querySelectorAll("[data-zone-corner]")];
const cutAt = (i: number) => {
  const c = corners()[i];
  if (!c) throw new Error(`no corner ${i}`);
  fireEvent.contextMenu(c);
};

beforeEach(() => {
  calls.rooms.mockResolvedValue(ok({ rooms: [zone(SQUARE)], links: [] }));
  calls.undo.mockResolvedValue(ok(null));
  useChecks.setState({
    picked: roomKey({ map: "FakeKeep", room: 3, part: "b" }),
  });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  for (const t of toasts()) toast.dismiss(t.id);
  useChecks.setState({ picked: null });
  useShell.setPath("pages", undefined);
});

test("a zone's corners show with its card open and debug on, until its outline is edited", async () => {
  await show(false);
  expect(corners()).toHaveLength(0);
  cleanup();
  await show();
  expect(corners()).toHaveLength(4);
  act(() =>
    startOutline(
      { map: "FakeKeep", leaf: LEAF, room: 3, zone: "b", floor: "1F" },
      SQUARE,
    ),
  );
  expect(corners()).toHaveLength(0);
  act(() => useShell.setPath("pages.outline", undefined));
  await waitFor(() => expect(corners()).toHaveLength(4));
  act(() => useChecks.setState({ picked: null }));
  expect(corners()).toHaveLength(0);
});

test.each([
  ["on another floor", { floor: "2F" }],
  ["in a place not hand-owned", { drawn: false }],
])("a zone %s shows no corners", async (_, more) => {
  calls.rooms.mockResolvedValue(ok({ rooms: [zone(SQUARE, more)], links: [] }));
  await show();
  expect(corners()).toHaveLength(0);
});

test("a right-click saves the outline without the corner, says what moved, and its undo lasts to the next edit", async () => {
  calls.save.mockImplementation(async () =>
    ok({
      joined: moved(0),
      left: moved(2),
      unplaced: [],
      version: version + 1,
    }),
  );
  const panel = await show();
  cutAt(3);
  // A second one before the map reads the zone again would put it back.
  cutAt(0);
  await waitFor(() => expect(toasts()).toHaveLength(1));
  expect(calls.save).toHaveBeenCalledTimes(1);
  expect(calls.save).toHaveBeenCalledWith(
    "FakeKeep",
    LEAF,
    "b",
    TRIANGLE,
    "1F",
  );
  const [said] = toasts();
  expect(said?.text).toBe("Corner deleted. 2 checks went back to the room");
  calls.rooms.mockResolvedValue(ok({ rooms: [zone(TRIANGLE)], links: [] }));
  await act(async () =>
    panel.setState({ dev: { ...OFF, on: true, logic: logic() } }),
  );
  await waitFor(() => expect(corners()).toHaveLength(3));
  expect(toasts()).toHaveLength(1);
  said?.action?.run();
  await waitFor(() => expect(calls.undo).toHaveBeenCalled());
  act(() => panel.setState({ dev: { ...OFF, on: true, logic: logic() } }));
  expect(toasts().map((t) => t.text)).not.toContain(said?.text);
});

test("the last three corners stay, and say why", async () => {
  calls.rooms.mockResolvedValue(ok({ rooms: [zone(TRIANGLE)], links: [] }));
  await show();
  cutAt(0);
  expect(calls.save).not.toHaveBeenCalled();
  expect(toasts()[0]?.text).toBe("An outline keeps at least 3 corners");
});

test("a save that fails says why, and the corner can be deleted again", async () => {
  calls.save.mockResolvedValue({ status: "error", error: "no such zone" });
  await show();
  cutAt(3);
  await waitFor(() => expect(toasts()[0]?.text).toContain("no such zone"));
  cutAt(3);
  await waitFor(() => expect(calls.save).toHaveBeenCalledTimes(2));
});
