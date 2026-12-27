import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Area, DevRoom } from "@/bindings";
import { TooltipProvider } from "@/components/ui/tooltip";
import { OFF } from "@/features/map-view/dev-view";
import { field, keep, room, state } from "@/features/map-view/fixture";
import { startOutline } from "@/features/map-view/outline-draft";
import { OutlineLayer } from "@/features/map-view/outline-layer";
import {
  createPanel,
  type Panel,
  PanelContext,
} from "@/features/map-view/panel-store";
import { PenButton } from "@/features/map-view/pen-button";
import { PenHint } from "@/features/map-view/pen-hint";
import { PenLayer } from "@/features/map-view/pen-layer";
import { RoomCard } from "@/features/map-view/room-card";
import { partPick, roomKey } from "@/features/map-view/rooms-data";
import { openRuler } from "@/features/map-view/ruler-tool";
import { type Level, WORLD } from "@/lib/map/levels";
import { toast } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import { onBothMaps, spot, viewNow } from "@/test/both-maps";
import { OnMap } from "@/test/on-map";

const part = (n: number, leaf: string, drawn = true): DevRoom => ({
  room: n,
  part: "a",
  leaf,
  name: "Fake",
  part_name: null,
  checks: [],
  keys: [],
  live: true,
  place: "fake",
  drawn,
  rules: [],
  switches: [],
  exits: [],
  outline: [],
  floor: null,
  label: null,
  heights: [],
  measured: false,
  height: null,
  stays: false,
  both_ages: null,
});

const HALL = "dungeons/fake-keep/room-03-fake-hall";
const FAKE = "areas/fake-field/map-child";

/** Each map's rooms, by a logic version of each test's own: a map's are
 * kept for a version. */
const answers = vi.hoisted(() => ({ rooms: vi.fn(), version: 100 }));

const square = (from: number, to: number) => [
  [
    [from, from],
    [to, from],
    [to, to],
    [from, to],
  ],
];

vi.mock("@/bindings", () => ({
  commands: {
    devMapRooms: answers.rooms,
    devMapOutlines: async () => ({
      status: "ok",
      data: { shapes: [], doors: [], switches: [], exits: [], landmarks: [] },
    }),
    devRuleWords: async () => ({ status: "ok", data: [] }),
    mapGameRooms: async () => ({
      status: "ok",
      data: {
        "1F": [
          { room: 3, name: "Fake Hall", outline: square(0, 10), label: [5, 5] },
          { room: 9, name: null, outline: square(20, 30), label: [25, 25] },
          { room: 4, name: null, outline: square(12, 18), label: [15, 15] },
        ],
        B1: [
          {
            room: 3,
            name: "Fake Hall",
            outline: square(40, 50),
            label: [45, 45],
          },
        ],
      },
    }),
  },
}));

beforeEach(() => {
  answers.version++;
  answers.rooms.mockImplementation(async (map: string) => ({
    status: "ok",
    data: {
      rooms:
        map === "FakeKeep"
          ? [
              part(3, HALL),
              part(4, "dungeons/fake-keep/room-04-fake-loft", false),
            ]
          : [part(1, FAKE)],
      links: [],
    },
  }));
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  useChecks.setState({ picked: null });
  useShell.setPath("pages", undefined);
});

const KEEP: Level = { area: "FakeKeep", age: 0, floor: "1F" };
const FIELD: Level = { area: "FakeField", age: 0, floor: null };

const pages = () => useShell.getState().pages;

/** The map of `area` on `level` in dev mode, with the Draw button, its
 * hint and the layers that take its clicks. */
function map(area: Area | undefined, level: Level, dev = true) {
  const store = createPanel({
    dev: {
      ...OFF,
      on: dev,
      logic: { disk: true, error: null, rules: {}, version: answers.version },
    },
    state: state(),
    synced: true,
    level,
  } as Partial<Panel>);
  render(
    <PanelContext value={store}>
      <TooltipProvider>
        <PenButton />
        <PenHint />
        <OnMap>
          <PenLayer r={1} area={area} level={level} frame={[0, 0, 200, 200]} />
          <OutlineLayer
            area={area}
            level={level}
            frame={[0, 0, 200, 200]}
            r={1}
          />
        </OnMap>
      </TooltipProvider>
    </PanelContext>,
  );
  return store;
}

const button = () => screen.getByRole("button", { name: "Draw a zone" });

/** The pen's surface, once what its clicks need is read. */
const surface = () =>
  waitFor(() => {
    const s = document.querySelector("[data-pen-surface].cursor-crosshair");
    if (!s) throw new Error("no surface to click");
    return s;
  });

/** Takes the pen out and clicks the map at `x`, `z`. */
async function first(x: number, z: number) {
  fireEvent.click(button());
  fireEvent.click(await surface(), { clientX: x, clientY: z, detail: 1 });
}

onBothMaps(() => {
  test("a dungeon's first corner says which room the zone is in, opens its card, and the next clicks add corners", async () => {
    map(keep(), KEEP);
    await first(5, 5);
    expect(pages()?.outline).toMatchObject({
      map: "FakeKeep",
      leaf: HALL,
      room: 3,
      zone: null,
      floor: "1F",
      ring: [spot(5, 5)],
    });
    expect(pages()?.pen).toBeUndefined();
    expect(useChecks.getState().picked).toBe(
      roomKey({ map: "FakeKeep", room: 3, part: "a" }),
    );
    const next = document.querySelector("[data-outline-surface]");
    if (!next) throw new Error("no outline surface");
    fireEvent.click(next, { clientX: 8, clientY: 5, detail: 1 });
    expect(pages()?.outline?.ring).toEqual([spot(5, 5), spot(8, 5)]);
  });

  test("in 3D a corner clicked on a lower floor starts the zone there", async () => {
    const view = viewNow();
    if (!view) return;
    const low = vi.spyOn(view, "floorAt").mockReturnValue("B1");
    map(keep(), KEEP);
    await first(45, 45);
    expect(low).toHaveBeenCalledWith(5);
    expect(pages()?.outline).toMatchObject({ room: 3, floor: "B1" });
  });

  test("an area's zone is in its map's one room, wherever its first corner", async () => {
    map(field(), FIELD);
    await first(40, 60);
    expect(pages()?.outline).toMatchObject({
      map: "FakeField_Child",
      leaf: FAKE,
      room: 1,
      floor: null,
      ring: [spot(40, 60)],
    });
  });

  test("a grotto's zone is in its area's map", async () => {
    const grotto = room();
    map(grotto, { area: grotto.name, age: 0, floor: "1F" });
    await first(150, 90);
    expect(pages()?.outline).toMatchObject({
      map: "FakeField_Child",
      leaf: FAKE,
    });
  });

  test("a first corner in no room, in one logic lacks or in a place not moved says why, and the pen stays out", async () => {
    const said = vi.spyOn(toast, "info");
    map(keep(), KEEP);
    await first(50, 50);
    expect(said).toHaveBeenLastCalledWith("No room there: click in one");
    fireEvent.click(await surface(), { clientX: 25, clientY: 25, detail: 1 });
    expect(said).toHaveBeenLastCalledWith("Logic doesn't have room 9");
    fireEvent.click(await surface(), { clientX: 15, clientY: 15, detail: 1 });
    expect(said).toHaveBeenLastCalledWith("Move this place first");
    expect(pages()?.outline).toBeUndefined();
    expect(pages()?.pen).toBe(true);
  });

  test("the button and Escape put the pen away, and the ruler and the pen each other", () => {
    map(keep(), KEEP);
    fireEvent.click(button());
    expect(button().getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByRole("status")).toBeTruthy();
    fireEvent.click(button());
    expect(pages()?.pen).toBeUndefined();
    fireEvent.click(button());
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(pages()?.pen).toBeUndefined();
    fireEvent.click(button());
    act(openRuler);
    expect(pages()?.pen).toBeUndefined();
    fireEvent.click(button());
    expect(pages()?.ruler).toBeUndefined();
  });

  test("the world map's Draw button is off", () => {
    map(undefined, WORLD);
    expect(button().getAttribute("aria-disabled")).toBe("true");
  });

  test("the outline a click starts outlives its card's first mount in strict mode, and goes with the card", async () => {
    const at = { map: "FakeKeep", room: 3, part: "a" };
    const store = map(keep(), KEEP);
    act(() => {
      startOutline({
        map: at.map,
        leaf: HALL,
        room: 3,
        zone: null,
        floor: "1F",
      });
      useChecks.setState({ picked: roomKey(at) });
    });
    const card = render(
      <StrictMode>
        <PanelContext value={store}>
          <RoomCard pick={partPick(at)} onClose={() => {}} />
        </PanelContext>
      </StrictMode>,
    );
    expect(pages()?.outline).toBeDefined();
    act(() => useChecks.setState({ picked: null }));
    card.unmount();
    expect(pages()?.outline).toBeUndefined();
  });
});
