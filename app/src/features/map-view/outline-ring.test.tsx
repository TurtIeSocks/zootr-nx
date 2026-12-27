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
import { state } from "@/features/map-view/fixture";
import { MapCard } from "@/features/map-view/map-card";
import { startOutline } from "@/features/map-view/outline-draft";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { roomKey } from "@/features/map-view/rooms-data";
import { type Corner, partsOf } from "@/lib/map/rings";
import { toast, toasts } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import { onBothMaps, placed, spot } from "@/test/both-maps";
import { DraftMap } from "@/test/draft-map";
import { drag, found, press } from "@/test/map-points";

const calls = vi.hoisted(() => ({
  rooms: vi.fn(),
  draw: vi.fn(),
  save: vi.fn(),
  undo: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: {
    devMapRooms: calls.rooms,
    devMapOutlines: async () => ({
      status: "ok",
      data: {
        shapes: [{ room: 2, part: "a", label: [1, 2, 3] }],
        doors: [],
        switches: [],
        exits: [],
        landmarks: [],
      },
    }),
    devDrawZone: calls.draw,
    devOutlineZones: calls.save,
    devUndo: calls.undo,
  },
}));

const LEAF = "dungeons/fake-keep/room-02-fake-hall";
const HALL = { map: "FakeKeep", leaf: LEAF, room: 2, floor: "1F" };

const outline = () => useShell.getState().pages?.outline;
const picked = () => useChecks.getState().picked;

const ok = (data: unknown) => ({ status: "ok", data });
const none = { checks: 0, switches: 0, exits: 0 };

/** The map's version, new for each test: rooms are read once for each. */
let version = 200;

/** What a save numbered `edit` moved: one check into the zone. */
const sorted = (edit: number) => ({
  joined: { ...none, checks: 1 },
  left: none,
  unplaced: [],
  floorless: [],
  edit,
  version,
});

/** Draws on the keep's map. */
const show = () =>
  render(
    <PanelContext
      value={createPanel({
        state: state(),
        level: { area: "FakeKeep", age: 0, floor: "1F" },
        dev: { ...OFF, on: true, logic: { version } as DevLogic },
      })}
    >
      <DraftMap />
    </PanelContext>,
  );

beforeEach(() => {
  version++;
  calls.rooms.mockResolvedValue(
    ok({
      rooms: [
        {
          room: 2,
          part: "b",
          part_name: "New Zone 4",
          outline: [],
        } as unknown as DevRoom,
      ],
      links: [],
    }),
  );
  act(() => startOutline({ ...HALL, zone: "b" }));
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  vi.unstubAllGlobals();
  useChecks.setState({ picked: null });
  useShell.setPath("pages", undefined);
  for (const t of toasts()) toast.dismiss(t.id);
});

const click = (x: number, y: number, detail = 1) =>
  fireEvent.click(found("[data-outline-surface]"), {
    clientX: x,
    clientY: y,
    detail,
  });

const corner = (i: number) => found(`[data-corner="0:${i}"]`);

const TRIANGLE: Corner[] = [
  [10, 10],
  [50, 10],
  [50, 50],
];

/** The ring that clicks at `points` draw. */
const ring = (...points: Corner[]) => points.map(([x, z]) => spot(x, z));

/** Clicks the triangle's corners. */
const triangle = () => {
  for (const [x, z] of TRIANGLE) click(x, z);
};

onBothMaps(() => {
  test("clicks add corners, two quick ones two, and one on a corner none", () => {
    show();
    click(1, 1);
    click(5, 1);
    click(5, 5, 2);
    fireEvent.click(corner(2), { detail: 2 });
    expect(outline()?.ring).toEqual(ring([1, 1], [5, 1], [5, 5]));
  });

  test("the keys undo and redo each change in turn, nothing past the ends, and a change ends the redo", () => {
    show();
    triangle();
    fireEvent.contextMenu(corner(1));
    const cut = [spot(10, 10), spot(50, 50)];
    expect(outline()?.ring).toEqual(cut);
    press();
    expect(outline()?.ring).toEqual(ring(...TRIANGLE));
    press({ metaKey: false, ctrlKey: true });
    fireEvent.keyDown(window, { key: "Backspace" });
    expect(outline()?.ring).toHaveLength(1);
    for (let i = 0; i < 5; i++) press();
    expect(outline()?.ring).toEqual([]);
    press({ shiftKey: true, key: "Z" });
    press({ metaKey: false, ctrlKey: true, key: "y" });
    press({ shiftKey: true });
    expect(outline()?.ring).toEqual(ring(...TRIANGLE));
    for (let i = 0; i < 5; i++) press({ shiftKey: true });
    expect(outline()?.ring).toEqual(cut);
    press();
    click(9, 9);
    press({ shiftKey: true });
    expect(outline()?.ring).toHaveLength(4);
    expect(calls.undo).not.toHaveBeenCalled();
  });

  test("in a text box the keys are the text's", () => {
    show();
    click(1, 1);
    const { container } = render(<input />);
    const field = container.querySelector("input") as HTMLInputElement;
    press({}, field);
    fireEvent.keyDown(field, { key: "Backspace" });
    expect(outline()?.ring).toHaveLength(1);
  });

  test("a corner drags as one change, and a right press or a shaky click moves none", () => {
    show();
    triangle();
    drag(
      corner(2),
      [
        [50, 50],
        [70, 70],
      ],
      2,
    );
    drag(corner(2), [
      [50, 50],
      [51, 51],
    ]);
    expect(outline()?.ring).toEqual(ring(...TRIANGLE));
    drag(corner(2), [
      [50, 50],
      [60, 60],
      [70, 70],
      [80, 80],
    ]);
    expect(outline()?.ring[2]).toEqual(spot(80, 80));
    // Dragged, the first corner doesn't close the ring.
    drag(corner(0), [
      [10, 10],
      [20, 20],
    ]);
    expect(outline()?.saving).toBeUndefined();
    press();
    press();
    expect(outline()?.ring).toEqual(ring(...TRIANGLE));
  });

  test("a dot halfway between two corners adds one, on a click or a drag", () => {
    show();
    triangle();
    // None from the last corner to the first: that edge isn't drawn yet.
    expect(document.querySelectorAll("[data-between]")).toHaveLength(2);
    fireEvent.click(found('[data-between="0:0"]'));
    expect(outline()?.ring[1]).toEqual(spot(30, 10));
    press();
    drag(found('[data-between="0:1"]'), [
      [50, 30],
      [60, 30],
      [70, 35],
    ]);
    expect(outline()?.ring).toEqual(
      ring([10, 10], [50, 10], [70, 35], [50, 50]),
    );
    press();
    expect(outline()?.ring).toEqual(ring(...TRIANGLE));
  });

  test("the first corner closes a new zone, saved by the next number, and an undo opens its ring again", async () => {
    act(() => startOutline({ ...HALL, zone: null }));
    calls.draw.mockImplementation(async () =>
      ok({ zone: "c", sorted: sorted(7) }),
    );
    show();
    click(10, 10);
    click(50, 10);
    fireEvent.click(corner(0));
    expect(outline()?.saving).toBeUndefined();
    click(50, 50);
    fireEvent.click(corner(0));
    expect(document.querySelector("[data-corner]")).toBeNull();
    await waitFor(() => expect(outline()).toBeUndefined());
    expect(calls.draw).toHaveBeenCalledTimes(1);
    expect(calls.draw).toHaveBeenCalledWith(
      {
        map: "FakeKeep",
        leaf: LEAF,
        floor: "1F",
        ...partsOf([ring(...TRIANGLE)]),
      },
      "New Zone 5",
      [1, 2, 3],
      false,
    );
    expect(picked()).toBe(roomKey({ ...HALL, part: "c" }));
    expect(useShell.getState().pages?.naming).toBe(picked());
    expect(toasts()[0]?.text).toBe("New Zone 5 saved. 1 check joined the zone");

    calls.undo.mockImplementation(async () =>
      ok({ edit: 7, what: "new zone", version }),
    );
    press();
    await waitFor(() => expect(outline()?.ring).toEqual(ring(...TRIANGLE)));
    expect(calls.undo).toHaveBeenLastCalledWith(false);
    expect(picked()).toBe(roomKey({ ...HALL, part: "a" }));
    expect(toasts()[0]?.text).toBe("Undid the new zone");
    // Its corners undo on from there, and redo up to the save.
    press();
    expect(outline()?.ring).toHaveLength(2);
    press({ shiftKey: true });
    press({ shiftKey: true });
    await waitFor(() => expect(outline()).toBeUndefined());
    expect(calls.undo).toHaveBeenLastCalledWith(true);
    expect(picked()).toBe(roomKey({ ...HALL, part: "c" }));
  });

  test("a zone's first outline saves on it, naming what had no floor and what no position, and one that fails stays open", async () => {
    calls.save.mockResolvedValueOnce({
      status: "error",
      error: "no such zone",
    });
    show();
    triangle();
    fireEvent.click(corner(0));
    await waitFor(() => expect(toasts()[0]?.text).toContain("no such zone"));
    expect(outline()).toMatchObject({ ring: ring(...TRIANGLE) });
    expect(outline()?.saving).toBeUndefined();
    calls.save.mockImplementation(async () =>
      ok({
        ...sorted(8),
        unplaced: ["Fake gate"],
        floorless: ["Fake Pot"],
      }),
    );
    fireEvent.click(corner(0));
    await waitFor(() => expect(outline()).toBeUndefined());
    expect(calls.save).toHaveBeenLastCalledWith([
      {
        zone: "b",
        outline: {
          map: "FakeKeep",
          leaf: LEAF,
          floor: "1F",
          ...partsOf([ring(...TRIANGLE)]),
        },
      },
    ]);
    expect(toasts()[0]?.text).toBe(
      "Outline saved. 1 check joined the zone. No floor there, sorted by the outline alone: Fake Pot. No position, left where they were: Fake gate",
    );
  });

  test("a corner drawn near another zone's border lands on it, where a dot shows", async () => {
    const beside = [
      [
        [70, 0],
        [90, 0],
        [90, 90],
        [70, 90],
      ],
    ];
    calls.rooms.mockResolvedValue(
      ok({
        rooms: [
          { room: 2, part: "c", floor: "1F", outline: beside } as DevRoom,
        ],
        links: [],
      }),
    );
    show();
    await act(() => new Promise<void>((done) => setTimeout(done)));
    const surface = found("[data-outline-surface]");
    fireEvent.pointerMove(surface, { clientX: 64, clientY: 40 });
    expect(placed(found("[data-snap]"))).toEqual([70, 40]);
    click(64, 40);
    fireEvent.pointerMove(surface, { clientX: 30, clientY: 40 });
    expect(document.querySelector("[data-snap]")).toBeNull();
    click(30, 40);
    expect(outline()?.ring).toEqual(ring([70, 40], [30, 40]));
  });

  test("a redo with nothing undone says so", async () => {
    act(() => useShell.setPath("pages.outline", undefined));
    calls.undo.mockResolvedValue(ok(null));
    show();
    press({ shiftKey: true });
    await waitFor(() =>
      expect(toasts()[0]?.text).toContain("There's nothing to redo"),
    );
  });

  test("Escape stops the draft before an open card sees it", () => {
    const anchor = document.body.appendChild(document.createElement("div"));
    const onClose = vi.fn();
    render(
      <MapCard anchor={anchor} onClose={onClose} label="Check detail">
        card
      </MapCard>,
    );
    show();
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(outline()).toBeUndefined();
    expect(onClose).not.toHaveBeenCalled();
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(onClose).toHaveBeenCalled();
  });
});
