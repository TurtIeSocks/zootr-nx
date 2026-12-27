import { act, cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Area, DevLogic, MapShown } from "@/bindings";
import { OFF } from "@/features/map-view/dev-view";
import { mapShown, state } from "@/features/map-view/fixture";
import {
  askSave,
  beginPaint,
  openPaint,
  paintNow,
  setPaint,
  withSquares,
} from "@/features/map-view/paint-tool";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { openPart, roomKey } from "@/features/map-view/rooms-data";
import { type View3d, View3dContext } from "@/features/map-view/view-3d";
import { toast, toasts } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";
import { EditKeys } from "@/test/edit-keys";
import { fakeStage } from "@/test/fake-stage";
import { press } from "@/test/map-points";
import { PaintLayer } from "./paint-layer";

const calls = vi.hoisted(() => ({
  rooms: vi.fn(),
  painted: vi.fn(),
  outline: vi.fn(),
  draw: vi.fn(),
  save: vi.fn(),
  undo: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: {
    devMapRooms: calls.rooms,
    mapGameRooms: async () => ({ status: "ok", data: { "1F": [HALL] } }),
    mapPainted: calls.painted,
    mapPaintOutline: calls.outline,
    devDrawZone: calls.draw,
    devOutlineZones: calls.save,
    devUndo: calls.undo,
  },
}));

const LEAF = "dungeons/fake-keep/room-02-fake-hall";
const SQUARE = [
  [0, 0],
  [90, 0],
  [90, 90],
  [0, 90],
];
const HALL = { room: 2, outline: [SQUARE] };
const HOME = { map: "FakeKeep", room: 2 };

const ok = (data: unknown) => ({ status: "ok", data });
const none = { checks: 0, switches: 0, exits: 0 };

const RINGS = [SQUARE.map(([x = 0, z = 0]) => [x / 9, z / 9])];
const HEIGHTS = [[1, 1, 1, 1]];

/** The map's version, new for each test: rooms are read once for each. */
let version = 700;

const sorted = () => ({
  joined: none,
  left: none,
  unplaced: [],
  floorless: [],
  edit: version,
  version,
});

const part = (part: string, outline: unknown) => ({
  ...HOME,
  part,
  leaf: LEAF,
  drawn: true,
  part_name: part === "a" ? null : `Fake ${part}`,
  outline,
  heights: [],
  height: 1,
  floor: part === "a" ? null : "1F",
});

const body = (...at: [number, number, number][]) =>
  new Float32Array(at.flatMap(([x, y, z]) => [x, y, z, y, y, y, y]));

const paint = (...at: [number, number, number][]) =>
  act(() => {
    beginPaint();
    setPaint({
      painted: withSquares(paintNow()?.painted ?? new Map(), body(...at))
        .painted,
    });
  });

/** The paint's layer on the keep's first floor. Returns what draws it in
 * another state. */
const show = async () => {
  const panel = createPanel({
    state: state(),
    level: { area: "FakeKeep", age: 0, floor: "1F" },
    dev: { ...OFF, on: true, logic: { version } as DevLogic },
  });
  const keep = panel.getState().state.areas.find((a) => a.name === "FakeKeep");
  const view = { floorAt: () => "1F" } as unknown as View3d;
  const { stage } = fakeStage();
  const layer = (shown: MapShown) => (
    <PanelContext value={panel}>
      <EditKeys />
      <View3dContext value={view}>
        <svg role="presentation">
          <PaintLayer
            stage={stage}
            area={keep as Area}
            level={{ area: "FakeKeep", age: 0, floor: "1F" }}
            frame={[0, 0, 100, 100]}
            shown={shown}
          />
        </svg>
      </View3dContext>
    </PanelContext>
  );
  const { rerender } = render(layer(mapShown()));
  // Its rooms are read.
  await act(async () => {});
  return (shown: MapShown) => rerender(layer(shown));
};

beforeEach(() => {
  version++;
  useUi.setState({ mapThree: true });
  calls.rooms.mockResolvedValue(
    ok({
      rooms: [part("a", []), part("b", [SQUARE]), part("c", [SQUARE])],
      links: [],
    }),
  );
  calls.painted.mockResolvedValue(ok("ground"));
  calls.outline.mockResolvedValue(
    ok({ rings: RINGS, heights: HEIGHTS, at: [5, 1, 6], off: 0 }),
  );
  calls.draw.mockImplementation(async () =>
    ok({ zone: "d", sorted: sorted() }),
  );
  calls.save.mockImplementation(async () => ok(sorted()));
  calls.undo.mockImplementation(async () =>
    ok({ edit: version, what: "new zone", version }),
  );
  vi.stubGlobal("fetch", async () => ({
    ok: true,
    arrayBuffer: async () => body([1, 1, 1], [2, 1, 1]).buffer,
  }));
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  vi.unstubAllGlobals();
  useChecks.setState({ picked: null });
  useShell.setPath("pages", undefined);
  useUi.setState({ mapThree: false });
  for (const t of toasts()) toast.dismiss(t.id);
});

const OUTLINE = {
  map: "FakeKeep",
  leaf: LEAF,
  floor: "1F",
  rings: RINGS,
  heights: HEIGHTS,
};

test("paint saves as a new zone, ready to name, and an undo brings it back", async () => {
  openPaint("brush");
  await show();
  paint([1, 1, 1]);
  paint([2, 1, 1]);
  act(askSave);
  await waitFor(() => expect(paintNow()).toBeUndefined());
  const [, , asked] = calls.outline.mock.calls[0] ?? [];
  expect(asked.squares).toEqual([
    [1, 1, 1],
    [2, 1, 1],
  ]);
  expect(asked.had).toBeNull();
  expect(asked.others).toHaveLength(2);
  expect(calls.draw).toHaveBeenCalledWith(
    OUTLINE,
    "New Zone 1",
    [5, 1, 6],
    false,
  );
  const zone = roomKey({ ...HOME, part: "d" });
  expect(useChecks.getState().picked).toBe(zone);
  expect(useShell.getState().pages?.naming).toBe(zone);

  press();
  await waitFor(() => expect(paintNow()?.painted.size).toBe(2));
  expect(paintNow()?.saving).toBeUndefined();
  // A redo makes the save again.
  press({ shiftKey: true });
  await waitFor(() => expect(paintNow()).toBeUndefined());
  expect(calls.undo).toHaveBeenLastCalledWith(true);
  // Its strokes undo on from there, and then there's no save to redo.
  press();
  await waitFor(() => expect(paintNow()?.painted.size).toBe(2));
  press();
  expect(paintNow()?.painted.size).toBe(1);
  press({ shiftKey: true });
  expect(calls.undo).toHaveBeenCalledTimes(3);
});

test("the zone picked shows its ground, and a change to it saves on it", async () => {
  openPart({ ...HOME, part: "b" });
  openPaint("brush");
  await show();
  await waitFor(() => expect(paintNow()?.base?.size).toBe(2));
  expect(paintNow()?.zone?.label).toBe("Fake b");
  act(askSave);
  expect(paintNow()?.saving).toBeUndefined();
  paint([3, 1, 1]);
  calls.outline.mockResolvedValueOnce(
    ok({ rings: RINGS, heights: HEIGHTS, at: [5, 1, 6], off: 6 }),
  );
  act(askSave);
  await waitFor(() => expect(paintNow()).toBeUndefined());
  const [, , asked] = calls.outline.mock.calls[0] ?? [];
  expect(asked.had.rings).toEqual([SQUARE]);
  expect(asked.others).toHaveLength(1);
  expect(calls.save).toHaveBeenCalledWith([{ zone: "b", outline: OUTLINE }]);
  expect(toasts()[0]?.text).toBe(
    "Outline saved. 2 m² of it takes the floor above or below: check it there",
  );
});

test("a save that fails, or that changes nothing, leaves the paint out", async () => {
  openPart({ ...HOME, part: "b" });
  openPaint("brush");
  await show();
  await waitFor(() => expect(paintNow()?.base?.size).toBe(2));
  paint([3, 1, 1]);
  calls.outline.mockResolvedValueOnce({ status: "error", error: "too small" });
  act(askSave);
  await waitFor(() => expect(toasts()[0]?.text).toContain("too small"));
  await waitFor(() => expect(paintNow()?.saving).toBeUndefined());
  calls.outline.mockResolvedValueOnce(
    ok({ rings: [SQUARE], heights: HEIGHTS, at: [5, 1, 6], off: 0 }),
  );
  act(askSave);
  await waitFor(() =>
    expect(toasts()[0]?.text).toContain("Too little changed"),
  );
  await waitFor(() => expect(paintNow()?.saving).toBeUndefined());
  expect(paintNow()?.painted.size).toBe(3);
  expect(calls.save).not.toHaveBeenCalled();
});

test("paint stays on another floor or water level, and goes with the age", async () => {
  openPaint("bucket");
  const draw = await show();
  paint([1, 1, 1]);
  draw(mapShown({ at: "2F", water: 1 }));
  expect(paintNow()?.painted.size).toBe(1);
  draw(mapShown({ child: false }));
  expect(paintNow()?.painted.size).toBe(0);
});
