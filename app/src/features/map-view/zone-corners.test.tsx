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
import { type Corner, partsOf, type Rings, raised } from "@/lib/map/rings";
import { toast, toasts } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import { GROUND, onBothMaps, spot } from "@/test/both-maps";
import { drag, found } from "@/test/map-points";
import { OnMap } from "@/test/on-map";

const calls = vi.hoisted(() => ({
  rooms: vi.fn(),
  save: vi.fn(),
  undo: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: {
    devMapRooms: calls.rooms,
    devOutlineZones: calls.save,
    devUndo: calls.undo,
  },
}));

const SQUARE: Rings = [
  [
    [0, 0],
    [40, 0],
    [40, 40],
    [0, 40],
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
    outline: partsOf(outline).rings,
    heights: partsOf(outline).heights,
    height: 4,
    floor: "1F",
    label: [2, 2],
    drawn: true,
    ...more,
  }) as DevRoom;

const ok = (data: unknown) => ({ status: "ok", data });
const sorted = (checks: number) =>
  ok({
    joined: moved(0),
    left: moved(checks),
    unplaced: [],
    floorless: [],
    edit: 1,
    version: version + 1,
  });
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
      <OnMap>
        <ZoneCorners
          area={keep()}
          level={level}
          frame={[0, 0, 100, 100]}
          r={1}
        />
      </OnMap>
    </PanelContext>,
  );
  await act(() => new Promise<void>((done) => setTimeout(done)));
  return panel;
}

const corners = () => [...document.querySelectorAll("[data-corner]")];
const cutAt = (i: number) => {
  const c = corners()[i];
  if (!c) throw new Error(`no corner ${i}`);
  fireEvent.contextMenu(c);
};

beforeEach(() => {
  calls.rooms.mockResolvedValue(ok({ rooms: [zone(SQUARE)], links: [] }));
  calls.undo.mockResolvedValue(
    ok({ edit: 1, what: "outline change", version: version + 2 }),
  );
  useChecks.setState({
    picked: roomKey({ map: "FakeKeep", room: 3, part: "b" }),
  });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  vi.unstubAllGlobals();
  for (const t of toasts()) toast.dismiss(t.id);
  useChecks.setState({ picked: null });
  useShell.setPath("pages", undefined);
});

onBothMaps(() => {
  test("a zone's corners show with its card open and debug on, until another is drawn", async () => {
    await show(false);
    expect(corners()).toHaveLength(0);
    cleanup();
    await show();
    expect(corners()).toHaveLength(4);
    act(() =>
      startOutline({
        map: "FakeKeep",
        leaf: LEAF,
        room: 3,
        zone: "b",
        floor: "1F",
      }),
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
    calls.rooms.mockResolvedValue(
      ok({ rooms: [zone(SQUARE, more)], links: [] }),
    );
    await show();
    expect(corners()).toHaveLength(0);
  });

  const rings = () =>
    useShell.getState().pages?.zoneEdits?.[
      roomKey({ map: "FakeKeep", room: 3, part: "b" })
    ];
  const saved = (outline: Rings, part = "b") => ({
    zone: part,
    outline: {
      map: "FakeKeep",
      leaf: LEAF,
      ...partsOf(outline),
      floor: "1F",
    },
  });

  /** The map reads the zone again, outlined as `outline`. */
  async function reread(
    panel: Awaited<ReturnType<typeof show>>,
    outline: Rings,
  ) {
    calls.rooms.mockResolvedValue(ok({ rooms: [zone(outline)], links: [] }));
    await act(async () =>
      panel.setState({ dev: { ...OFF, on: true, logic: logic() } }),
    );
  }

  test("a right-click saves the outline without the corner, says what moved, and its undo lasts to the next edit", async () => {
    calls.save.mockImplementation(async () => sorted(2));
    const panel = await show();
    cutAt(3);
    expect(corners()).toHaveLength(3);
    await waitFor(() => expect(toasts()).toHaveLength(1));
    expect(calls.save).toHaveBeenCalledTimes(1);
    expect(calls.save).toHaveBeenCalledWith([saved(TRIANGLE)]);
    const [said] = toasts();
    expect(said?.text).toBe("Corner deleted. 2 checks went back to the room");
    await reread(panel, TRIANGLE);
    await waitFor(() => expect(rings()).toBeUndefined());
    expect(corners()).toHaveLength(3);
    expect(toasts()).toHaveLength(1);
    said?.action?.run();
    await waitFor(() => expect(calls.undo).toHaveBeenCalledWith(false));
    await reread(panel, SQUARE);
    expect(toasts().map((t) => t.text)).not.toContain(said?.text);
  });

  test("a corner drags, and a dot between two adds one, each saved as it's let go", async () => {
    calls.save.mockImplementation(async () => sorted(0));
    const panel = await show();
    // One on each edge, the last corner's back to the first too.
    expect(document.querySelectorAll("[data-between]")).toHaveLength(4);
    drag(found('[data-corner="0:2"]'), [
      [40, 40],
      [50, 50],
      [60, 60],
    ]);
    const [square = []] = SQUARE;
    const out: Rings = [square.map((p, i) => (i === 2 ? spot(60, 60) : p))];
    await waitFor(() => expect(calls.save).toHaveBeenCalledTimes(1));
    expect(calls.save).toHaveBeenLastCalledWith([saved(out)]);
    await waitFor(() => expect(toasts()[0]?.text).toBe("Corner moved"));
    await reread(panel, out);
    await waitFor(() => expect(rings()).toBeUndefined());
    drag(found('[data-between="0:3"]'), [
      [0, 20],
      [0, 30],
      [-10, 30],
    ]);
    const added: Rings = [[...(out[0] ?? []), spot(-10, 30)]];
    await waitFor(() => expect(calls.save).toHaveBeenCalledTimes(2));
    expect(calls.save).toHaveBeenLastCalledWith([saved(added)]);
    await waitFor(() => expect(toasts()[0]?.text).toBe("Corner added"));
  });

  test("a change made while another saves builds on it, and is saved after it", async () => {
    let first: (answer: unknown) => void = () => {};
    calls.save.mockImplementationOnce(
      () => new Promise((done) => (first = done)),
    );
    calls.save.mockImplementation(async () => sorted(0));
    await show();
    fireEvent.click(found('[data-between="0:0"]'));
    await waitFor(() => expect(calls.save).toHaveBeenCalledTimes(1));
    cutAt(4);
    await act(async () => {});
    expect(calls.save).toHaveBeenCalledTimes(1);
    await act(async () => first(sorted(0)));
    const [a, ...rest] = TRIANGLE[0] ?? [];
    expect(calls.save).toHaveBeenLastCalledWith([
      saved([[a ?? [0, 0], spot(20, 0, 4), ...rest]]),
    ]);
    expect(corners()).toHaveLength(4);
    expect(toasts().map((t) => t.text)).toEqual(["Corner deleted"]);
  });

  test("the last three corners stay, and say why", async () => {
    calls.rooms.mockResolvedValue(ok({ rooms: [zone(TRIANGLE)], links: [] }));
    await show();
    cutAt(0);
    expect(calls.save).not.toHaveBeenCalled();
    expect(toasts()[0]?.text).toBe("An outline keeps at least 3 corners");
  });

  test("a save that fails says why, and puts the corner back", async () => {
    calls.save.mockResolvedValue({ status: "error", error: "no such zone" });
    await show();
    cutAt(3);
    await waitFor(() => expect(toasts()[0]?.text).toContain("no such zone"));
    expect(corners()).toHaveLength(4);
  });

  /** A square beside the zone's, its left side 30 off the zone's right. */
  const BESIDE: Rings = [
    [
      [70, 0],
      [90, 0],
      [90, 40],
      [70, 40],
    ],
  ];

  /** Both zones on the map, the open one named `b`. */
  const both = () =>
    calls.rooms.mockResolvedValue(
      ok({ rooms: [zone(SQUARE), zone(BESIDE, { part: "c" })], links: [] }),
    );

  const of = (part: string, handle: string) =>
    found(`[data-zone-corners="${part}"] [data-corner="${handle}"]`);

  test("Edit zones shows every zone's corners, the open one's on top, and two change at once", async () => {
    both();
    calls.save.mockImplementation(async () => sorted(0));
    await show();
    expect(corners()).toHaveLength(4);
    act(() => useShell.setPath("pages.editZones", true));
    const order = () =>
      [...document.querySelectorAll("[data-zone-corners]")].map((g) =>
        g.getAttribute("data-zone-corners"),
      );
    expect(order()).toEqual(["c", "b"]);
    act(() => useChecks.setState({ picked: null }));
    expect(order()).toEqual(["b", "c"]);
    fireEvent.contextMenu(of("b", "0:0"));
    fireEvent.contextMenu(of("c", "0:0"));
    expect(corners()).toHaveLength(6);
  });

  test("a dragged corner snaps to another zone's corner, or else its border, but not with Alt held", async () => {
    both();
    calls.save.mockImplementation(async () => sorted(0));
    await show();
    const c = of("b", "0:2");
    fireEvent.pointerDown(c, { pointerId: 1, clientX: 40, clientY: 40 });
    const to = (clientX: number, clientY: number, more = {}) => {
      fireEvent.pointerMove(c, { pointerId: 1, clientX, clientY, ...more });
      return rings()?.[0]?.[2];
    };
    expect(to(66, 37)).toEqual(spot(70, 40));
    expect(to(66, 20)).toEqual(spot(70, 20));
    expect(to(66, 20, { altKey: true })).toEqual(spot(66, 20));
    expect(to(50, 20)).toEqual(spot(50, 20));
  });

  /** A square that shares the zone's right side. */
  const JOINED: Rings = [
    [
      [40, 0],
      [80, 0],
      [80, 40],
      [40, 40],
    ],
  ];

  const at = (rings: Rings, i: number, p: Corner): Rings => [
    (rings[0] ?? []).map((q, j) => (j === i ? p : q)),
  ];

  test("a corner two zones share moves both in one save, and with Alt held as it starts only the one", async () => {
    calls.rooms.mockResolvedValue(
      ok({ rooms: [zone(SQUARE), zone(JOINED, { part: "c" })], links: [] }),
    );
    calls.save.mockImplementation(async () => sorted(0));
    await show();
    const c = of("b", "0:2");
    drag(c, [
      [40, 40],
      [40, 60],
    ]);
    await waitFor(() => expect(calls.save).toHaveBeenCalledTimes(1));
    expect(calls.save).toHaveBeenLastCalledWith([
      saved(at(SQUARE, 2, spot(40, 60))),
      saved(at(JOINED, 3, [40, 60]), "c"),
    ]);
    fireEvent.pointerDown(c, { pointerId: 1, clientX: 40, clientY: 60 });
    fireEvent.pointerMove(c, {
      pointerId: 1,
      clientX: 20,
      clientY: 60,
      altKey: true,
    });
    expect(rings()).toEqual(at(SQUARE, 2, spot(20, 60)));
    const other = roomKey({ map: "FakeKeep", room: 3, part: "c" });
    expect(useShell.getState().pages?.zoneEdits?.[other]).toEqual(
      at(JOINED, 3, [40, 60]),
    );
  });

  test("a corner two zones share goes to one height where they're on one floor, and stays on its own where not", async () => {
    const high = (rings: Rings, y: number): Rings =>
      rings.map((ring) => ring.map((c) => raised(c, y)));
    calls.save.mockImplementation(async () => sorted(0));
    for (const [theirs, after] of [
      [4.5, spot(40, 60, GROUND)[2] ?? 4.5],
      [30, 30],
    ] as const) {
      calls.save.mockClear();
      calls.rooms.mockResolvedValue(
        ok({
          rooms: [
            zone(high(SQUARE, 4)),
            zone(high(JOINED, theirs), { part: "c" }),
          ],
          links: [],
        }),
      );
      await show();
      drag(of("b", "0:2"), [
        [40, 40],
        [40, 60],
      ]);
      await waitFor(() => expect(calls.save).toHaveBeenCalledTimes(1));
      expect(calls.save.mock.lastCall?.[0]?.[1]).toEqual(
        saved(at(high(JOINED, theirs), 3, [40, 60, after]), "c"),
      );
      cleanup();
      useShell.setPath("pages", undefined);
    }
  });

  test("a corner behind other ground keeps to its own height", async () => {
    const high = SQUARE.map((ring) => ring.map((c) => raised(c, 30)));
    calls.save.mockImplementation(async () => sorted(0));
    calls.rooms.mockResolvedValue(ok({ rooms: [zone(high)], links: [] }));
    await show();
    drag(of("b", "0:2"), [
      [40, 40],
      [60, 60],
    ]);
    await waitFor(() => expect(calls.save).toHaveBeenCalledTimes(1));
    expect(calls.save.mock.lastCall?.[0]).toEqual([
      saved(at(high, 2, [60, 60, 30])),
    ]);
  });
});
