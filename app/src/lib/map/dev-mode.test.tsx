import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { state } from "@/features/map-view/fixture";
import { row } from "@/routes/checks/fixture";
import { TeleportSpot } from "@/routes/dev/shared/actors";
import { MapTab } from "@/routes/map-tab/map-tab";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { useMap } from "@/stores/map";
import { useUi } from "@/stores/ui";
import { toasted } from "@/test/toasts";

/** The warps asked for: to a check by hash and spot, to a part, and what
 * the next warp to a check answers when not the usual. */
const warps = vi.hoisted(() => ({
  checks: [] as string[],
  places: [] as string[],
  answer: undefined as Promise<unknown> | undefined,
}));

/** The shortcuts the menus list, and those taken, by label. */
const quick = vi.hoisted(() => ({
  shortcuts: [] as { area: string; label: string }[],
  taken: [] as string[],
}));

/** The field's child map with two arrivals, and the keep's. */
const PARTS = vi.hoisted(() => {
  const at = (place: string) => ({
    place,
    beside: null,
    spot: "auto",
    label: place.slice(place.indexOf("/") + 1),
  });
  return [
    {
      area: "FakeField",
      map: "FakeField_Child",
      room: null,
      label: "Child",
      landings: [
        at("FakeField_Child/FakeBridge"),
        at("FakeField_Child/FakeGate"),
      ],
    },
    {
      area: "FakeKeep",
      map: "FakeKeep",
      room: null,
      label: "Whole dungeon",
      landings: [at("FakeKeep/FakeDoor")],
    },
  ];
});

vi.mock("@/bindings", async () => {
  const { row } = await import("@/routes/checks/fixture");
  const { pin } = await import("@/features/map-view/fixture");
  // Every pinnable check: the seed's two, and one it didn't deal.
  const every = ["Near", "Far", "Off"].map((name, i) => ({
    spot: row(String(i + 1), "Fake Field", name).spot,
    pin: pin(String(i + 1), "FakeField_Child", 10 + i * 20, 10),
  }));
  const ok = (data: unknown) => Promise.resolve({ status: "ok", data });
  return {
    commands: {
      devLogicWatch: async () => {},
      devWarpCheck: (hash: string, spot: string) => {
        warps.checks.push(`${hash} ${spot}`);
        return warps.answer ?? ok("sent, then warped beside it");
      },
      devWarpPart: (place: string, beside: string | null, spot: string) => {
        warps.places.push(beside ? `${place} ${beside} ${spot}` : place);
        return ok("sent");
      },
      devMapParts: () => ok(PARTS),
      devShortcuts: () => ok(quick.shortcuts),
      devTakeShortcut: (label: string) => {
        quick.taken.push(label);
        return ok({ done: [], met_before: [] });
      },
      gameOptions: () =>
        ok({
          places: [
            "FakeKeep/FakeDoor",
            "FakeField_Child/FakeGate",
            "FakeField_Child/FakeBridge",
          ],
          spawns: [],
          items: [],
          names: [],
          quests: {},
        }),
      mapState: () => Promise.resolve({ status: "ok", data: state() }),
      mapStates: () => Promise.resolve({ status: "error", error: "no game" }),
      mapHere: () => Promise.resolve({ status: "error", error: "no game" }),
      gameClock: () => Promise.resolve({ status: "error", error: "no game" }),
      mapUnseen: () =>
        Promise.resolve({
          status: "ok",
          data: { unmapped: [], unvisited: ["FakeField"] },
        }),
      plandoPins: () =>
        Promise.resolve({
          status: "ok",
          data: {
            // A gift, besides: no map places it.
            spots: [
              ...every.map((e) => e.spot),
              row("4", "Fake Field", "Gift").spot,
            ],
            pins: every.map((e) => e.pin),
          },
        }),
      checksDetails: () =>
        Promise.resolve({
          status: "ok",
          data: { steps: [], ages: [], room: null },
        }),
    },
    events: { devLogicChanged: { listen: async () => () => {} } },
  };
});

afterEach(() => {
  cleanup();
  quick.shortcuts = [];
  quick.taken = [];
  vi.unstubAllGlobals();
  useUi.setPath("mapDev", false);
  useUi.setPath("checks.filter", "all");
  useUi.setPath("mapReveal", "all");
  useUi.setPath("warpSpot", "auto");
  useConfig.setPath("config.dev_tools", false);
  useMap.setState({ state: state() });
  warps.checks = [];
  warps.places = [];
  warps.answer = undefined;
});

/** The seed's rows: Near in logic, Far needing a song. */
const ROWS = [
  row("1", "Fake Field", "Near", { status: "in_logic" }),
  row("2", "Fake Field", "Far", {
    status: { needs: { items: ["Item_FakeSong"] } },
  }),
];

/** The Map tab on the world map, Developer Tools `on`. */
async function open(on: boolean) {
  useConfig.setPath("config.dev_tools", on);
  useChecks.setState({ loaded: true, id: 7, rows: ROWS });
  render(<MapTab />);
  await screen.findByRole("img", { name: "World map" });
}

/** Opens Fake Field from the world map. */
async function field() {
  fireEvent.click(screen.getByRole("button", { name: /^Fake Field/ }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
}

/** Presses `key` with the shortcut's modifiers. */
const press = (key: string, more: Partial<KeyboardEventInit> = {}) =>
  act(() => {
    window.dispatchEvent(
      new KeyboardEvent("keydown", { key, metaKey: true, ...more }),
    );
  });

test("the dev mode button shows only with Developer Tools on", async () => {
  await open(false);
  expect(screen.queryByRole("button", { name: "Map dev mode" })).toBeNull();
  act(() => useConfig.setPath("config.dev_tools", true));
  const button = screen.getByRole("button", {
    name: "Map dev mode",
    pressed: false,
  });
  fireEvent.click(button);
  expect(useUi.getPath("mapDev")).toBe(true);
  expect(button.getAttribute("aria-pressed")).toBe("true");
});

test("⌘⇧D toggles dev mode, and only with Developer Tools on", async () => {
  await open(false);
  press("D", { shiftKey: true });
  expect(useUi.getPath("mapDev")).toBe(false);
  act(() => useConfig.setPath("config.dev_tools", true));
  press("d");
  expect(useUi.getPath("mapDev")).toBe(false);
  press("D", { shiftKey: true });
  expect(useUi.getPath("mapDev")).toBe(true);
  press("d", { metaKey: false, ctrlKey: true, shiftKey: true });
  expect(useUi.getPath("mapDev")).toBe(false);
});

test("dev mode ignores the filter and the reveal setting", async () => {
  useUi.setPath("checks.filter", "logic");
  useUi.setPath("mapReveal", "visited");
  await open(true);
  await screen.findByRole("button", { name: "Fake Field, not visited yet" });
  act(() => useUi.setPath("mapDev", true));
  await screen.findByRole("button", { name: /^Fake Field:/ });
  await field();
  expect(screen.getByRole("button", { name: "Near, Available" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Far, Needs 1" })).toBeTruthy();
  act(() => useUi.setPath("mapDev", false));
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: /^Far,/ })).toBeNull(),
  );
});

test("a check the seed didn't deal is drawn hollow and its card says so", async () => {
  await open(true);
  expect(screen.queryByRole("button", { name: /^Off,/ })).toBeNull();
  act(() => useUi.setPath("mapDev", true));
  await field();
  const off = await screen.findByRole("button", { name: "Off, not dealt" });
  expect(off.getAttribute("data-undealt")).toBe("true");
  fireEvent.click(off);
  const card = await screen.findByRole("dialog", { name: "Check detail" });
  expect(within(card).getByText(/didn't deal this check/)).toBeTruthy();
});

test("in dev mode a card shows what its check holds with no click", async () => {
  await open(true);
  await field();
  fireEvent.click(screen.getByRole("button", { name: "Near, Available" }));
  let card = await screen.findByRole("dialog", { name: "Check detail" });
  expect(
    within(card).getByRole("button", { name: "Show what it holds" }),
  ).toBeTruthy();
  act(() => useUi.setPath("mapDev", true));
  card = await screen.findByRole("dialog", { name: "Check detail" });
  await within(card).findByText("Holds:");
  expect(within(card).getByText("Item in Near")).toBeTruthy();
  expect(
    within(card).queryByRole("button", { name: "Show what it holds" }),
  ).toBeNull();
});

test("with no seed, dev mode shows every check with no status", async () => {
  await open(true);
  act(() => {
    useChecks.setState({ id: null, rows: [], doors: [] });
    useMap.setState({ state: state({ id: null, pins: [] }) });
  });
  await screen.findByRole("heading", { name: "No seed yet" });
  act(() => useUi.setPath("mapDev", true));
  await screen.findByRole("img", { name: "World map" });
  await field();
  await screen.findByRole("button", { name: "Near, not dealt" });
  expect(screen.getByRole("button", { name: "Off, not dealt" })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Near, not dealt" }));
  const card = await screen.findByRole("dialog", { name: "Check detail" });
  expect(within(card).getByText(/The run has no seed yet/)).toBeTruthy();
});

/** Near's card in dev mode. */
async function nearCard() {
  await open(true);
  await field();
  act(() => useUi.setPath("mapDev", true));
  fireEvent.click(screen.getByRole("button", { name: "Near, Available" }));
  return screen.findByRole("dialog", { name: "Check detail" });
}

/** Picks `spot` from the open spot menu. */
async function pick(spot: string) {
  const menu = await screen.findByRole("menu");
  fireEvent.click(
    within(menu).getByRole("menuitem", { name: new RegExp(`^${spot}`) }),
  );
}

test("a check's card warps there in dev mode, and a check off the map has no warp", async () => {
  await open(true);
  await field();
  fireEvent.click(screen.getByRole("button", { name: "Near, Available" }));
  let card = await screen.findByRole("dialog", { name: "Check detail" });
  expect(within(card).queryByRole("button", { name: /^Warp here/ })).toBeNull();
  act(() => useUi.setPath("mapDev", true));
  card = await screen.findByRole("dialog", { name: "Check detail" });
  fireEvent.click(
    await within(card).findByRole("button", { name: /^Warp here/ }),
  );
  await within(card).findByText("sent, then warped beside it");
  expect(warps.checks).toEqual(["1 auto"]);
  fireEvent.click(screen.getByRole("button", { name: "Gift" }));
  card = await screen.findByRole("dialog", { name: "Check detail" });
  await within(card).findByText(/didn't deal this check/);
  expect(within(card).queryByRole("button", { name: /^Warp here/ })).toBeNull();
});

test("a hovered check's card stays open until its warp answers, and toasts why it failed", async () => {
  let answer: (said: unknown) => void = () => {};
  warps.answer = new Promise((r) => {
    answer = r;
  });
  await open(true);
  await field();
  act(() => useUi.setPath("mapDev", true));
  const near = screen.getByRole("button", { name: "Near, Available" });
  fireEvent.pointerEnter(near);
  const card = await screen.findByRole("dialog", { name: "Check preview" });
  fireEvent.pointerLeave(near);
  fireEvent.pointerEnter(card);
  fireEvent.click(
    await within(card).findByRole("button", { name: /^Warp here/ }),
  );
  // The pointer goes off to watch the game while Link warps.
  fireEvent.pointerLeave(card);
  await new Promise((r) => setTimeout(r, 400));
  expect(screen.getByRole("dialog", { name: "Check preview" })).toBe(card);
  await act(async () =>
    answer({ status: "error", error: "no spot by Near passes" }),
  );
  await toasted("no spot by Near passes");
  await new Promise((r) => setTimeout(r, 400));
  expect(screen.getByRole("dialog", { name: "Check preview" })).toBe(card);
  fireEvent.pointerEnter(card);
  fireEvent.pointerLeave(card);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
});

test("Warp here leads with Auto, and a spot picked from its menu warps there and leads", async () => {
  const card = await nearCard();
  fireEvent.click(
    await within(card).findByRole("button", { name: "Warp here · Auto" }),
  );
  await waitFor(() => expect(warps.checks).toEqual(["1 auto"]));
  fireEvent.pointerDown(
    within(card).getByRole("button", { name: "Where by it to land" }),
    { button: 0, ctrlKey: false },
  );
  await pick("Top");
  await waitFor(() => expect(warps.checks).toEqual(["1 auto", "1 top"]));
  const lead = await screen.findByRole("button", { name: "Warp here · Top" });
  fireEvent.click(lead);
  await waitFor(() =>
    expect(warps.checks).toEqual(["1 auto", "1 top", "1 top"]),
  );
});

test("a spot picked in the dev panel leads the map's Warp here too", async () => {
  render(<TeleportSpot />);
  fireEvent.click(screen.getByRole("button", { name: "Side: Auto" }));
  await pick("Left");
  expect(screen.getByRole("button", { name: "Side: Left" })).toBeTruthy();
  const card = await nearCard();
  fireEvent.click(
    await within(card).findByRole("button", { name: "Warp here · Left" }),
  );
  await waitFor(() => expect(warps.checks).toEqual(["1 left"]));
});

test("pressing an area's warp opens its menu without arming the map's drag", async () => {
  await open(true);
  act(() => useUi.setPath("mapDev", true));
  const map = screen.getByRole("img", { name: "World map" });
  const box = map.getAttribute("viewBox");
  const capture = vi.fn();
  map.setPointerCapture = capture;
  // jsdom lays nothing out: screen and world points are one.
  const same = { inverse: () => same } as unknown as DOMMatrix;
  (map as unknown as SVGSVGElement).getScreenCTM = () => same;
  vi.stubGlobal(
    "DOMPoint",
    class {
      constructor(
        readonly x: number,
        readonly y: number,
      ) {}
      matrixTransform() {
        return this;
      }
    },
  );
  const mark = await screen.findByRole("button", {
    name: "Warp to Fake Field",
  });
  fireEvent.pointerDown(mark, {
    button: 0,
    buttons: 1,
    clientX: 10,
    clientY: 10,
  });
  await screen.findByRole("menu");
  fireEvent.pointerMove(map, { buttons: 1, clientX: 60, clientY: 60 });
  expect(capture).not.toHaveBeenCalled();
  // A press on the map whose release the open menu takes: the mouse
  // heading for the menu, no button held, must not drag the map.
  fireEvent.pointerDown(map, {
    button: 0,
    buttons: 1,
    clientX: 10,
    clientY: 10,
  });
  fireEvent.pointerMove(map, { buttons: 0, clientX: 60, clientY: 60 });
  expect(capture).not.toHaveBeenCalled();
  expect(map.getAttribute("viewBox")).toBe(box);
});

test("in dev mode an area on the world map warps to its part's arrival nearest its middle, or any other", async () => {
  await open(true);
  expect(
    screen.queryByRole("button", { name: "Warp to Fake Field" }),
  ).toBeNull();
  act(() => useUi.setPath("mapDev", true));
  const mark = await screen.findByRole("button", {
    name: "Warp to Fake Field",
  });
  fireEvent.pointerDown(mark, { button: 0, ctrlKey: false });
  const menu = await screen.findByRole("menu");
  const items = within(menu).getAllByRole("menuitem");
  expect(items.map((i) => i.textContent)).toEqual([
    "Warp hereFakeBridge",
    "FakeGate",
  ]);
  fireEvent.click(within(menu).getByRole("menuitem", { name: /Warp here/ }));
  await waitFor(() =>
    expect(warps.places).toEqual(["FakeField_Child/FakeBridge"]),
  );
  fireEvent.pointerDown(mark, { button: 0, ctrlKey: false });
  fireEvent.click(
    within(await screen.findByRole("menu")).getByRole("menuitem", {
      name: "FakeGate",
    }),
  );
  await waitFor(() =>
    expect(warps.places).toEqual([
      "FakeField_Child/FakeBridge",
      "FakeField_Child/FakeGate",
    ]),
  );
});

test("an area's warps end with its shortcuts, each taken by its label", async () => {
  quick.shortcuts = [{ area: "FakeField", label: "Fake moment" }];
  await open(true);
  act(() => useUi.setPath("mapDev", true));
  const mark = await screen.findByRole("button", {
    name: "Warp to Fake Field",
  });
  fireEvent.pointerDown(mark, { button: 0, ctrlKey: false });
  const menu = await screen.findByRole("menu");
  const items = within(menu).getAllByRole("menuitem");
  expect(items.map((i) => i.textContent)).toEqual([
    "Warp hereFakeBridge",
    "FakeGate",
    "Fake moment",
  ]);
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Fake moment" }));
  await waitFor(() => expect(quick.taken).toEqual(["Fake moment"]));
  expect(warps.places).toEqual([]);
});
