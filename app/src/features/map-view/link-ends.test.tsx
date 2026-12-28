import { act, cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  commands,
  type DevLogic,
  type DevRoom,
  type LinkLine,
  type RoomOutlines,
} from "@/bindings";
import { OFF } from "@/features/map-view/dev-view";
import { keep, state } from "@/features/map-view/fixture";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { Rooms } from "@/features/map-view/rooms";
import { openPart, roomKey } from "@/features/map-view/rooms-data";
import type { View3d } from "@/features/map-view/view-3d";
import { ZoneCorners } from "@/features/map-view/zone-corners";
import type { Rings } from "@/lib/map/rings";
import { toast, toasts } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";
import { on3dMap, onBothMaps, placed, viewNow } from "@/test/both-maps";
import { drag, found } from "@/test/map-points";
import { OnMap } from "@/test/on-map";
import { HALL, link, ok, part } from "@/test/room-card";

const MAP = "FakeKeep";

const box = (x: number): [number, number][][] => [
  [
    [x, 0],
    [x + 40, 0],
    [x + 40, 40],
    [x, 40],
  ],
];

const zone = (key: string, x: number, more: Partial<DevRoom> = {}) =>
  part(2, key, HALL, {
    part_name: `Fake ${key}`,
    outline: box(x),
    floor: "1F",
    label: [x + 20, 20],
    ...more,
  });

const outlines = (rooms: DevRoom[]) =>
  ({
    shapes: rooms.map(({ room, part, floor, outline, label }) => ({
      room,
      part,
      floor,
      rings: outline,
      label: [label?.[0] ?? 0, 0, label?.[1] ?? 0],
      drawn: true,
    })),
    doors: [],
    switches: [],
    exits: [],
    landmarks: [],
  }) as RoomOutlines;

const WALKS = [
  link([2, "b", HALL], [2, "c"], "walk", "always"),
  link([2, "c", HALL], [2, "b"], "walk", "always"),
];

const PLACED: LinkLine["ends"] = [
  [30, 30],
  [50, 30],
];

const level = { area: "FakeKeep", age: 0 as const, floor: "1F" };

let version = 500;

const logic = () => ({ version: ++version }) as DevLogic;

const mock = (rooms: DevRoom[], links: LinkLine[]) => {
  vi.spyOn(commands, "devMapRooms").mockImplementation(() =>
    ok({ rooms, links }),
  );
  vi.spyOn(commands, "devMapOutlines").mockImplementation(() =>
    ok(outlines(rooms)),
  );
};

/** The map with zones `b` and `c` side by side, linked by `links`, and
 * `b`'s card open. */
async function show(links = WALKS, more: Partial<DevRoom> = {}) {
  mock([zone("b", 0, more), zone("c", 40)], links);
  const dev = { ...OFF, on: true, logic: logic() };
  const panel = createPanel({ state: state(), level, dev });
  openPart({ map: MAP, room: 2, part: "b" });
  const props = { area: keep(), level, frame: [0, 0, 100, 100], r: 1 } as const;
  render(
    <PanelContext value={panel}>
      <OnMap>
        <Rooms {...props} frame={[0, 0, 100, 100]} onLevel={() => {}} />
        <ZoneCorners {...props} frame={[0, 0, 100, 100]} />
      </OnMap>
    </PanelContext>,
  );
  await waitFor(() => found("[data-room-links] [data-pin]"));
  return panel;
}

const ends = () =>
  [...document.querySelectorAll("[data-link-end]")].map(placed);

const place = () =>
  vi
    .spyOn(commands, "devPlaceLink")
    .mockImplementation(() =>
      ok({ edit: 1, what: "link change", version: version + 1 }),
    );

beforeEach(() => {
  useUi.setState({ mapLinks: true, mapZones: true });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  for (const t of toasts()) toast.dismiss(t.id);
  useChecks.setState({ picked: null });
  useShell.setPath("pages", undefined);
  useUi.setState(useUi.getInitialState());
});

onBothMaps(() => {
  test("an end drags within its zone, saved as it's let go, and shows there until the map has it", async () => {
    const save = place();
    const panel = await show();
    expect(document.querySelectorAll("[data-pin]")).toHaveLength(1);
    const [start, end] = ends();
    drag(found('[data-link-end$=" 1"]'), [
      [end?.[0] ?? 0, end?.[1] ?? 0],
      [60, 25],
      [95, 30],
    ]);
    expect(ends()).toEqual([start, [80, 30]]);
    await waitFor(() => expect(toasts()[0]?.text).toBe("Arrow moved"));
    expect(save).toHaveBeenCalledExactlyOnceWith(
      { leaf: HALL, from: "b", to: 2, to_part: "c", via: "walk" },
      [start, [80, 30]],
    );
    mock(
      [zone("b", 0), zone("c", 40)],
      WALKS.map((l) => ({
        ...l,
        ends:
          l.from === "b"
            ? PLACED
            : [
                [50, 30],
                [30, 30],
              ],
      })),
    );
    act(() => panel.setState({ dev: { ...OFF, on: true, logic: logic() } }));
    await waitFor(() => expect(ends()).toEqual(PLACED));
  });

  test("a placed end goes with its zone while that moves, and stays in it", async () => {
    await show(WALKS.slice(0, 1).map((l) => ({ ...l, ends: PLACED })));
    expect(ends()).toEqual(PLACED);
    const key = roomKey({ map: MAP, room: 2, part: "c" });
    const edit = (rings: Rings) =>
      act(() => useShell.setPath("pages.zoneEdits", { [key]: rings }));
    edit(box(45));
    expect(ends()).toEqual([
      [30, 30],
      [55, 30],
    ]);
    const [ring = []] = box(40);
    edit([ring.map(([x, z]) => [x === 40 ? 60 : x, z])]);
    expect(ends()).toEqual([
      [30, 30],
      [60, 30],
    ]);
  });

  test("the ends show for the links of the part open, or of every one while zones are edited", async () => {
    await show();
    expect(ends()).toHaveLength(2);
    act(() => useChecks.setState({ picked: null }));
    expect(ends()).toHaveLength(0);
    act(() => useShell.setPath("pages.editZones", true));
    await waitFor(() => expect(ends()).toHaveLength(2));
    act(() => useUi.setState({ mapLinks: false }));
    expect(ends()).toHaveLength(0);
  });

  test.each([
    [
      "derive's guess",
      {
        links: WALKS.map((l) => ({ ...l, line: { ...l.line, guess: true } })),
        more: {},
      },
    ],
    [
      "one out of a place not hand-owned",
      { links: WALKS, more: { drawn: false } },
    ],
  ])("%s has no ends to drag", async (_, { links, more }) => {
    useUi.setState({ mapDerived: true });
    await show(links, more);
    expect(ends()).toHaveLength(0);
  });
});

on3dMap(() => {
  test("an end is as high as its zone by it, or in the air past a rim", async () => {
    const view = viewNow() as View3d;
    let ground = 107;
    vi.spyOn(view, "stand").mockImplementation(async () => ground);
    const marks = vi.spyOn(view, "follow");
    /** How high the arrow's start is, on ground that high. */
    const start = async (y: number) => {
      ground = y;
      marks.mockClear();
      const placed = WALKS.slice(0, 1).map((l) => ({ ...l, ends: PLACED }));
      await show(placed, { heights: [[101, 101, 108, 108]] });
      await act(async () => {});
      const at = marks.mock.calls.flatMap(([f]) => (f.at ? [f.at] : []));
      cleanup();
      return at.filter(([x, , z]) => x === 30 && z === 30).at(-1)?.[1];
    };
    expect(await start(107)).toBe(107);
    expect(await start(100)).toBe(108);
  });
});
