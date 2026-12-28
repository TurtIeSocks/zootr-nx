import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Area, DevLogic, MapShown } from "@/bindings";
import { OFF } from "@/features/map-view/dev-view";
import { DraftOptions } from "@/features/map-view/draft-options";
import { draftsShown, pickDraft } from "@/features/map-view/drafts";
import { mapShown, state } from "@/features/map-view/fixture";
import {
  closePaint,
  openPaint,
  paintNow,
  setPaint,
} from "@/features/map-view/paint-tool";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { type View3d, View3dContext } from "@/features/map-view/view-3d";
import { toast, toasts } from "@/lib/toast";
import type { PaintMoments } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";
import { fakeStage } from "@/test/fake-stage";
import { PaintLayer } from "./paint-layer";

const calls = vi.hoisted(() => ({
  drafts: vi.fn(),
  rooms: vi.fn(),
  stop: vi.fn(),
  outlines: vi.fn(),
  draw: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: {
    devMapRooms: calls.rooms,
    mapGameRooms: async () => ({ status: "ok", data: { "1F": [HALL] } }),
    mapDrafts: calls.drafts,
    mapDraftsStop: calls.stop,
    mapDraftOutlines: calls.outlines,
    devDrawZones: calls.draw,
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
const ROOM = {
  map: "FakeKeep",
  room: 2,
  part: "a",
  leaf: LEAF,
  drawn: true,
  part_name: null,
  outline: [],
  heights: [],
  height: 1,
  floor: null,
};

const ok = (data: unknown) => ({ status: "ok", data });

/** The map's version, new for each test: rooms are read once for each. */
let version = 900;

/** A square of ground at each spot, as the map's scheme serves them. */
const body = (...at: [number, number, number][]) =>
  new Float32Array(at.flatMap(([x, y, z]) => [x, y, z, y, y, y, y]));

/** The paint and the auto paint's options on the keep's first floor. Returns
 * what draws them in another state, or on another floor. Its second is 5 m
 * up. */
const show = async ({ strict = false } = {}) => {
  const panel = createPanel({
    state: state(),
    level: { area: "FakeKeep", age: 0, floor: "1F" },
    dev: { ...OFF, on: true, logic: { version } as DevLogic },
  });
  const keep = panel.getState().state.areas.find((a) => a.name === "FakeKeep");
  const view = {
    floorAt: (y: number) => (y < 5 ? "1F" : "2F"),
    footing: () => [1, 1, 1],
  } as unknown as View3d;
  const { stage } = fakeStage();
  const layer = (shown: MapShown, floor = "1F") => (
    <PanelContext value={panel}>
      <View3dContext value={view}>
        <DraftOptions />
        <svg role="presentation">
          <PaintLayer
            stage={stage}
            area={keep as Area}
            level={{ area: "FakeKeep", age: 0, floor }}
            frame={[0, 0, 100, 100]}
            shown={shown}
          />
        </svg>
      </View3dContext>
    </PanelContext>
  );
  const { rerender } = render(layer(mapShown()), { reactStrictMode: strict });
  // Its rooms are read.
  await act(async () => {});
  return (shown: MapShown, floor?: string) => rerender(layer(shown, floor));
};

const button = (name: string) =>
  screen.getByRole<HTMLButtonElement>("button", { name });

const click = (name: string) => fireEvent.click(button(name));

/** Drafts, and waits for them. */
const drafted = async () => {
  click("Draft");
  await waitFor(() => expect(paintNow()?.drafting).toBeUndefined());
};

beforeEach(() => {
  version++;
  calls.rooms.mockResolvedValue(ok({ rooms: [ROOM], links: [] }));
  calls.drafts.mockResolvedValue(
    ok({
      at: "drafts",
      each: [
        { size: 2, holds: 1 },
        { size: 1, holds: 1 },
      ],
    }),
  );
  vi.stubGlobal("fetch", async () => ({
    ok: true,
    arrayBuffer: async () => body([1, 1, 1], [2, 1, 1], [9, 1, 9]).buffer,
  }));
  openPaint("auto");
  setPaint({ least: 0 });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  vi.unstubAllGlobals();
  useShell.setPath("pages", undefined);
  for (const t of toasts()) toast.dismiss(t.id);
});

test("nothing is drafted until Draft is pressed, nor when a setting changes", async () => {
  await show();
  expect(calls.drafts).not.toHaveBeenCalled();
  act(() => setPaint({ step: 1 }));
  expect(calls.drafts).not.toHaveBeenCalled();
  await drafted();
  expect(calls.drafts).toHaveBeenCalledTimes(1);
  expect(calls.drafts.mock.calls[0]?.[2]).toMatchObject({ step: 1 });
  expect(paintNow()?.drafts).toHaveLength(2);
  expect(button("Draft").disabled).toBe(true);
  // A setting changed keeps them, and Draft can be pressed again.
  act(() => setPaint({ step: 0.5 }));
  expect(paintNow()?.drafts).toHaveLength(2);
  expect(button("Draft").disabled).toBe(false);
  expect(calls.drafts).toHaveBeenCalledTimes(1);
  // So does how big a hole they fill.
  act(() => setPaint({ step: 1 }));
  expect(button("Draft").disabled).toBe(true);
  act(() => setPaint({ fill: 5 }));
  expect(button("Draft").disabled).toBe(false);
  // Nothing was left to stop.
  expect(calls.stop).not.toHaveBeenCalled();
});

test("new drafts start with none picked", async () => {
  await show();
  await drafted();
  act(() => void pickDraft([9, 1, 9]));
  expect(paintNow()?.painted.size).toBe(1);
  act(() => setPaint({ step: 1 }));
  await drafted();
  expect(paintNow()?.painted.size).toBe(0);
});

test("Stop ends the drafting, and so does putting the tool away", async () => {
  calls.drafts.mockReturnValue(new Promise(() => {}));
  await show();
  click("Draft");
  await waitFor(() => expect(calls.drafts).toHaveBeenCalledTimes(1));
  click("Stop");
  await waitFor(() => expect(calls.stop).toHaveBeenCalledTimes(1));
  expect(calls.stop).toHaveBeenCalledWith(calls.drafts.mock.calls[0]?.[3]);
  expect(paintNow()?.drafts).toBeUndefined();
  click("Draft");
  await waitFor(() => expect(calls.drafts).toHaveBeenCalledTimes(2));
  act(() => closePaint());
  expect(calls.stop).toHaveBeenLastCalledWith(calls.drafts.mock.calls[1]?.[3]);
});

test("a drafting that fails says why, and can be pressed again", async () => {
  calls.drafts.mockResolvedValueOnce({ status: "error", error: "no ground" });
  await show();
  await drafted();
  expect(toasts()[0]?.text).toContain("no ground");
  expect(button("Draft").disabled).toBe(false);
});

test("drafts stay while another tool is out, and go with the age", async () => {
  const draw = await show();
  await drafted();
  act(() => openPaint("brush"));
  expect(paintNow()?.drafts).toHaveLength(2);
  draw(mapShown({ child: false }));
  expect(paintNow()?.drafts).toBeUndefined();
  expect(paintNow()?.cut).toBeUndefined();
});

test("Save all saves the drafts shown as one save", async () => {
  await show();
  await drafted();
  const outline = { rings: [SQUARE], heights: [[1, 1, 1, 1]], off: 0 };
  calls.outlines.mockResolvedValue(ok([{ ...outline, at: [5, 1, 6] }, null]));
  const none = { checks: 0, switches: 0, exits: 0 };
  calls.draw.mockResolvedValue(
    ok({
      joined: none,
      left: none,
      unplaced: [],
      floorless: [],
      edit: version,
      version,
    }),
  );
  click("Save all");
  await waitFor(() => expect(paintNow()).toBeUndefined());
  expect(calls.outlines.mock.calls[0]?.[2]).toHaveLength(2);
  expect(calls.draw).toHaveBeenCalledTimes(1);
  expect(calls.draw.mock.calls[0]?.[0]).toHaveLength(1);
  expect(toasts()[0]?.text).toContain("Saved 1 new zone. Left out 1");
});

test("only the drafts of the floor picked are shown, picked and saved", async () => {
  vi.stubGlobal("fetch", async () => ({
    ok: true,
    arrayBuffer: async () => body([1, 1, 1], [2, 1, 1], [9, 6, 9]).buffer,
  }));
  const shown = mapShown();
  const to = await show();
  to(shown);
  await drafted();
  const now = () => paintNow() as PaintMoments;
  const floors = () => draftsShown(now()).map((d) => d.floor);
  expect(floors()).toEqual(["1F"]);
  screen.getByText("1 draft");
  expect(pickDraft([9, 6, 9])).toBe(false);
  act(() => void pickDraft([1, 1, 1]));
  expect(now().painted.size).toBe(2);
  // Another floor has its own, with none picked and nothing worked out anew.
  to(shown, "2F");
  expect(floors()).toEqual(["2F"]);
  expect(now().painted.size).toBe(0);
  act(() => useShell.setPath("pages.allFloors", true));
  expect(floors()).toEqual(["1F", "2F"]);
  expect(calls.drafts).toHaveBeenCalledTimes(1);
});

test("a shift-click picks a draft as a click does", async () => {
  await show();
  await drafted();
  const ground = document.querySelector("[data-paint-surface]") as Element;
  fireEvent.click(ground, { shiftKey: true });
  expect(paintNow()?.painted.size).toBe(2);
  fireEvent.click(ground);
  expect(paintNow()?.painted.size).toBe(0);
});

test("a press before the map's zones are read waits for them", async () => {
  let read = (_: unknown) => {};
  calls.rooms.mockReturnValueOnce(new Promise((done) => (read = done)));
  await show();
  click("Draft");
  await act(async () => {});
  expect(button("Stop").disabled).toBe(false);
  expect(calls.drafts).not.toHaveBeenCalled();
  read(ok({ rooms: [ROOM], links: [] }));
  await waitFor(() => expect(paintNow()?.drafts).toHaveLength(2));
  expect(calls.drafts.mock.calls[0]?.[2].zones).toHaveLength(0);
});

test("a press before the map is drawn is kept, as a debug build draws it", async () => {
  setPaint({ drafting: true });
  await show({ strict: true });
  await waitFor(() => expect(paintNow()?.drafts).toHaveLength(2));
  expect(calls.drafts).toHaveBeenCalledTimes(1);
  expect(calls.stop).not.toHaveBeenCalled();
});
