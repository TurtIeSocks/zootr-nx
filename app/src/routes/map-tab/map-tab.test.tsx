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
import type { CheckKind } from "@/bindings";
import { state } from "@/features/map-view/fixture";
import { MapPanel } from "@/features/map-view/map-panel";
import { markKnown } from "@/lib/checks/rows";
import { row } from "@/routes/checks/fixture";
import { MapTab } from "@/routes/map-tab/map-tab";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { useMap } from "@/stores/map";
import { useUi } from "@/stores/ui";
import { choose } from "@/test/choose";

/** How often the page's frame drew: it draws with the tab's own
 * component, which a map error must leave alone. */
const drawn = vi.hoisted(() => ({ frames: 0 }));
vi.mock("@/components/page-header", async (original) => {
  const real = await original<typeof import("@/components/page-header")>();
  return {
    ...real,
    PanelPage: (props: React.ComponentProps<typeof real.PanelPage>) => {
      drawn.frames++;
      return real.PanelPage(props);
    },
  };
});

/** Link's age in the mocked game. */
const game = vi.hoisted(() => ({ child: true, at: [5, 0, 7] }));

/** What the minimap asked its drawer to show, and who hears it say. */
const drawer = vi.hoisted(() => ({
  asked: [] as (string | null)[],
  hear: [] as ((e: { payload: { hash: string | null } }) => void)[],
}));

vi.mock("@/bindings", () => ({
  commands: {
    devLogicWatch: async () => {},
    mapState: () => Promise.resolve({ status: "ok", data: state() }),
    mapPopOut: () => Promise.resolve({ status: "ok", data: null }),
    minimapDrawer: (hash: string | null) => {
      drawer.asked.push(hash);
      return Promise.resolve({ status: "ok", data: null });
    },
    mapStates: () => Promise.resolve({ status: "error", error: "no game" }),
    mapHere: () =>
      Promise.resolve({
        status: "ok",
        data: {
          map: "FakeKeep",
          at: game.at,
          floor: "B1",
          yaw: 0,
          child: game.child,
          area: null,
        },
      }),
    mapUnseen: () =>
      Promise.resolve({
        status: "ok",
        data: { unmapped: ["FakeKeep"], unvisited: ["FakeField"] },
      }),
    gameClock: () =>
      Promise.resolve({ status: "ok", data: { hour: 14, minute: 32 } }),
    checksDetails: () =>
      Promise.resolve({
        status: "ok",
        data: { steps: [], ages: [], room: null },
      }),
    // Dev mode asks for every pinnable check. Nothing the seed didn't deal.
    plandoPins: () =>
      Promise.resolve({
        status: "ok",
        data: { spots: [], pins: state().pins },
      }),
    // Dev mode's warp menus: no parts here.
    devMapParts: () => Promise.resolve({ status: "ok", data: [] }),
    devShortcuts: () => Promise.resolve({ status: "ok", data: [] }),
    gameOptions: () =>
      Promise.resolve({
        status: "ok",
        data: {
          places: [],
          spawns: [],
          items: [],
          names: [],
          quests: {},
          common: { values: [], quests: [] },
        },
      }),
  },
  events: {
    devLogicChanged: { listen: async () => () => {} },
    drawerCard: {
      listen: (cb: (typeof drawer.hear)[number]) => {
        drawer.hear.push(cb);
        return Promise.resolve(() => {});
      },
    },
  },
}));

afterEach(() => {
  cleanup();
  useMap.setState({ error: undefined });
  useUi.setPath("checks.filter", "all");
  useUi.setPath("checks.known", "all");
  useUi.setPath("mapDev", false);
  useConfig.setPath("config.dev_tools", false);
  useUi.setPath("mapReveal", "all");
  useUi.setPath("mapAuto", true);
  useUi.setPath("map.follow", null);
  useUi.setPath("map.query", "");
  useUi.setPath("mapBackground", null);
  useUi.setPath("mapPinSize", 1);
  useUi.setPath("mapHiddenKinds", []);
  useUi.setPath("mapDreamWorld", true);
  useUi.setPath("mapSkulltulas", false);
  useUi.setPath("mapHeartPieces", false);
  useChecks.setPath("unshuffled", []);
  game.child = true;
  game.at = [5, 0, 7];
  drawer.asked = [];
  drawer.hear = [];
});

/** The tab on Fake Field, with check 1 in logic and check 2 out of it. */
async function open() {
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: [
      row("1", "Fake Field", "Near", { status: "in_logic" }),
      row("2", "Fake Field", "Far", {
        status: { needs: { items: ["Item_FakeSong"] } },
      }),
      row("3", "Fake Field", "Gift"),
    ],
  });
  render(<MapTab />);
  await screen.findByRole("img", { name: "World map" });
  fireEvent.click(screen.getByRole("button", { name: /^Fake Field:/ }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
}

test("pins take the Checks tab's status colours", async () => {
  await open();
  const colour = (name: string) =>
    screen.getByRole("button", { name }).getAttribute("class");
  expect(colour("Near, Available")).toContain("text-available-ink");
  expect(colour("Far, Needs 1")).toContain("text-danger");
});

/** Opens the map's settings. */
const settings = () =>
  fireEvent.click(screen.getByRole("button", { name: "Map settings" }));

/** A check of one `kind`, in logic, on Fake Field. */
const ofKind = (hash: string, name: string, kind: CheckKind) =>
  row(hash, "Fake Field", name, {
    spot: { ...row(hash, "Fake Field", name).spot, kind },
    status: "in_logic",
  });

/** Opens the map's layers. */
const layers = () =>
  fireEvent.click(screen.getByRole("button", { name: /^Check layers/ }));

/** The radius of the disc a pin draws. */
const disc = (name: string) =>
  Number(
    screen
      .getByRole("button", { name })
      .querySelector("circle")
      ?.getAttribute("r"),
  );

/** The list beside the map. */
const mapList = () =>
  within(
    within(screen.getByRole("region", { name: "Checks on the map" })).getByRole(
      "list",
      { name: "Here" },
    ),
  );

test("a pin draws its check's kind, and the layers list says what each icon is", async () => {
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: [
      ofKind("1", "Near", "pot"),
      row("2", "Fake Field", "Far", { status: "in_logic" }),
    ],
  });
  render(<MapTab />);
  await screen.findByRole("img", { name: "World map" });
  fireEvent.click(screen.getByRole("button", { name: /^Fake Field:/ }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
  const icon = (name: string) =>
    screen.getByRole("button", { name }).querySelector("svg");
  expect(icon("Near, Available")).not.toBeNull();
  // A seed from before kinds were kept: a plain disc.
  expect(icon("Far, Available")).toBeNull();
  settings();
  await screen.findByRole("switch", { name: "Found items" });
  expect(screen.queryByText("Gold Skulltula")).toBeNull();
  layers();
  expect(
    await screen.findByRole("checkbox", { name: "Gold Skulltula" }),
  ).toBeTruthy();
});

test("the Size setting scales the check pins", async () => {
  await open();
  const near = () => disc("Near, Available");
  const one = near();
  settings();
  const slider = await screen.findByRole("slider", { name: "Checks size" });
  // The map's own radius is 1, and the slider rests on it at the default.
  expect(Number(slider.getAttribute("aria-valuemin"))).toBeLessThan(1);
  expect(Number(slider.getAttribute("aria-valuemax"))).toBeGreaterThan(1);
  expect(Number(slider.getAttribute("aria-valuenow"))).toBe(1);
  for (let i = 0; i < 5; i++) fireEvent.keyDown(slider, { key: "ArrowRight" });
  await waitFor(() => expect(near()).toBeCloseTo(one * 1.5, 6));
  expect(screen.getByText("150%")).toBeTruthy();
  // Hints have their own size, and dev mode's doors and landmarks theirs,
  // offered only in dev mode, which draws them.
  expect(screen.getByRole("slider", { name: "Hints size" })).toBeTruthy();
  expect(
    screen.queryByRole("slider", { name: "Doors & landmarks size" }),
  ).toBeNull();
});

test("a layer turned off takes its kind's pins and its list rows with it", async () => {
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: [ofKind("1", "Near", "pot"), ofKind("2", "Far", "chest")],
  });
  render(<MapTab />);
  await screen.findByRole("img", { name: "World map" });
  fireEvent.click(screen.getByRole("button", { name: /^Fake Field:/ }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
  layers();
  fireEvent.click(await screen.findByRole("checkbox", { name: "Pot" }));
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: /^Near,/ })).toBeNull(),
  );
  expect(screen.getByRole("button", { name: /^Far,/ })).toBeTruthy();
  expect(mapList().queryByRole("button", { name: "Near" })).toBeNull();
  expect(mapList().getByRole("button", { name: "Far" })).toBeTruthy();
  expect(useUi.getState().mapHiddenKinds).toEqual(["pot"]);
});

/** The tab on Fake Field, which leaves a Skulltula and a heart piece
 * unshuffled beside a pot, with the map's layers open. */
async function openUnshuffled() {
  const left = (hash: string, name: string, kind: CheckKind) => ({
    ...ofKind(hash, name, kind),
    unshuffled: true,
  });
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: [ofKind("4", "Near", "pot")],
    unshuffled: [left("1", "Web", "skulltula"), left("2", "Shelf", "heart")],
  });
  render(<MapTab />);
  await screen.findByRole("img", { name: "World map" });
  fireEvent.click(screen.getByRole("button", { name: /^Fake Field:/ }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
  layers();
}

const box = (name: string) => screen.findByRole("checkbox", { name });

test("each unshuffled layer pins and lists its own, and counts none", async () => {
  await openUnshuffled();
  const counted = useChecks.getState().total;
  const web = "Web, Available, not shuffled";
  expect(screen.queryByRole("button", { name: web })).toBeNull();
  fireEvent.click(await box("Gold Skulltula locations"));
  await screen.findByRole("button", { name: web });
  expect(mapList().getByRole("button", { name: "Web" })).toBeTruthy();
  expect(mapList().queryByRole("button", { name: "Shelf" })).toBeNull();
  fireEvent.click(await box("Piece of Heart locations"));
  await waitFor(() =>
    expect(mapList().getByRole("button", { name: "Shelf" })).toBeTruthy(),
  );
  fireEvent.click(await box("Gold Skulltula locations"));
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: web })).toBeNull(),
  );
  expect(useChecks.getState().total).toBe(counted);
});

test("hiding the Skulltula kind keeps the unshuffled ones", async () => {
  useUi.setPath("mapHiddenKinds", ["skulltula"]);
  useUi.setPath("mapSkulltulas", true);
  await openUnshuffled();
  await screen.findByRole("button", { name: "Web, Available, not shuffled" });
});

test("an unshuffled one Link took shows done", async () => {
  useUi.setPath("mapSkulltulas", true);
  await openUnshuffled();
  act(() =>
    useChecks.setPath("unshuffled", (rows) =>
      rows.map((r) => ({ ...r, checked: true })),
    ),
  );
  await screen.findByRole("button", { name: /^Web, Done, not shuffled/ });
});

test("a hidden kind comes off its area's badge", async () => {
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: [ofKind("1", "Near", "pot"), ofKind("2", "Far", "chest")],
  });
  render(<MapTab />);
  const badge = () =>
    screen.getByRole("button", { name: /^Fake Field:/ }).textContent;
  expect(await badge()).toBe("2");
  layers();
  fireEvent.click(await screen.findByRole("checkbox", { name: "Pot" }));
  await waitFor(() => expect(badge()).toBe("1"));
});

test("the Dream World's layer turned off takes only its checks", async () => {
  const near = ofKind("1", "Near", "pot");
  // A seed from before the area had our name: its folder still tells.
  const spot = { ...near.spot, area: "DreamWorld", area_name: "Fake Hall" };
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: [{ ...near, spot }, ofKind("2", "Far", "pot")],
  });
  render(<MapTab />);
  fireEvent.click(await screen.findByRole("button", { name: /^Fake Field:/ }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
  expect(screen.getByRole("button", { name: /^Near,/ })).toBeTruthy();
  layers();
  fireEvent.click(await box("Dream World checks"));
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: /^Near,/ })).toBeNull(),
  );
  expect(screen.getByRole("button", { name: /^Far,/ })).toBeTruthy();
  expect(mapList().queryByRole("button", { name: "Near" })).toBeNull();
  expect(mapList().getByRole("button", { name: "Far" })).toBeTruthy();
  expect(
    screen.getByRole("button", { name: "Check layers, 1 hidden" }),
  ).toBeTruthy();
  fireEvent.click(await box("Dream World checks"));
  await screen.findByRole("button", { name: /^Near,/ });
});

test("an area the layers empty keeps its badge at 0, and it still opens", async () => {
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: [ofKind("1", "Near", "pot"), ofKind("2", "Far", "pot")],
  });
  render(<MapTab />);
  const badge = () =>
    screen.getByRole("button", { name: /^Fake Field:/ }).textContent;
  expect(await badge()).toBe("2");
  layers();
  fireEvent.click(await screen.findByRole("checkbox", { name: "Pot" }));
  await waitFor(() => expect(badge()).toBe("0"));
  fireEvent.click(screen.getByRole("button", { name: /^Fake Field:/ }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
});

test("an area logic says Link can't get into wears a padlock, its count kept", async () => {
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: [ofKind("1", "Near", "pot"), ofKind("2", "Far", "chest")],
    unreached: [["FakeField_Child"], []],
  });
  render(<MapTab />);
  const badge = await screen.findByRole("button", {
    name: "Fake Field: 2 checks, 0 hints, out of reach",
  });
  expect(badge.textContent).toBe("2");
  expect(badge.querySelector("[data-locked]")).toBeTruthy();
  act(() => useChecks.setState({ unreached: [[], []] }));
  const open = await screen.findByRole("button", { name: /^Fake Field:/ });
  expect(open.querySelector("[data-locked]")).toBeNull();
});

test("a layer stays off in dev mode", async () => {
  useConfig.setPath("config.dev_tools", true);
  useUi.setPath("mapDev", true);
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: [ofKind("1", "Near", "pot"), ofKind("2", "Far", "chest")],
  });
  render(<MapTab />);
  await screen.findByRole("img", { name: "World map" });
  fireEvent.click(screen.getByRole("button", { name: /^Fake Field:/ }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
  layers();
  fireEvent.click(await screen.findByRole("checkbox", { name: "Pot" }));
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: /^Near,/ })).toBeNull(),
  );
  expect(screen.getByRole("button", { name: /^Far,/ })).toBeTruthy();
});

/** Types `query` into the list's search. */
const search = (query: string) =>
  fireEvent.change(screen.getByLabelText("Filter checks"), {
    target: { value: query },
  });

test("the search takes the pins and the area's badge with it, as a layer does", async () => {
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: [ofKind("1", "Near", "pot"), ofKind("2", "Far", "chest")],
  });
  render(<MapTab />);
  const badge = () =>
    screen.getByRole("button", { name: /^Fake Field:/ }).textContent;
  expect(await badge()).toBe("2");
  search("far");
  await waitFor(() => expect(badge()).toBe("1"));
  fireEvent.click(screen.getByRole("button", { name: /^Fake Field:/ }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
  expect(screen.queryByRole("button", { name: /^Near,/ })).toBeNull();
  expect(screen.getByRole("button", { name: /^Far,/ })).toBeTruthy();
  expect(mapList().queryByRole("button", { name: "Near" })).toBeNull();
});

test("in dev mode a tag searches its field, and out of it it's a word", async () => {
  useConfig.setPath("config.dev_tools", true);
  useUi.setPath("mapDev", true);
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: [ofKind("1", "Near", "pot"), ofKind("2", "Far", "chest")],
  });
  render(<MapTab />);
  await screen.findByRole("img", { name: "World map" });
  fireEvent.click(screen.getByRole("button", { name: /^Fake Field:/ }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
  search("kind:pot");
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: /^Far,/ })).toBeNull(),
  );
  expect(screen.getByRole("button", { name: /^Near,/ })).toBeTruthy();
  useUi.setPath("mapDev", false);
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: /^Near,/ })).toBeNull(),
  );
});

test("the Map tab's filter is the Checks tab's", async () => {
  await open();
  settings();
  choose("Checks", "Available");
  expect(useUi.getState().checks.filter).toBe("logic");
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: /^Far,/ })).toBeNull(),
  );
  useUi.setPath("checks.filter", "all");
  await screen.findByRole("button", { name: /^Far,/ });
});

test("the map's known filter is the Checks tab's, and narrows its pins", async () => {
  await open();
  const { rows } = useChecks.getState();
  act(() => useChecks.setState({ rows: markKnown(rows, ["1"]) }));
  settings();
  choose("Known filter", "Only known");
  expect(useUi.getState().checks.known).toBe("only");
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: /^Far,/ })).toBeNull(),
  );
  expect(
    screen.getByRole("button", { name: "Near, Available, known" }),
  ).toBeTruthy();
});

test("a check with no pin is listed off the map, and picks its check", async () => {
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Gift" }));
  expect(useChecks.getState().picked).toBe("3");
  const card = await screen.findByRole("dialog", { name: "Check detail" });
  expect(within(card).getByText("Gift")).toBeTruthy();
});

test("hovering a pin previews it, and a click keeps its card", async () => {
  useChecks.setPath("picked", null);
  await open();
  const near = screen.getByRole("button", { name: "Near, Available" });
  fireEvent.pointerEnter(near);
  const card = await screen.findByRole("dialog", { name: "Check preview" });
  expect(within(card).getByText("Near")).toBeTruthy();
  expect(
    within(card).queryByRole("button", { name: "Close check detail" }),
  ).toBeNull();
  fireEvent.pointerLeave(near);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

  fireEvent.click(near);
  const kept = await screen.findByRole("dialog", { name: "Check detail" });
  fireEvent.click(
    within(kept).getByRole("button", { name: "Close check detail" }),
  );
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(useChecks.getState().picked).toBeNull();
});

test("hovering another pin leaves the clicked card open beside it", async () => {
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Near, Available" }));
  await screen.findByRole("dialog", { name: "Check detail" });
  const gift = screen.getByRole("button", { name: "Gift" });
  fireEvent.pointerEnter(gift);
  const preview = await screen.findByRole("dialog", { name: "Check preview" });
  expect(within(preview).getByText("Gift")).toBeTruthy();
  const kept = screen.getByRole("dialog", { name: "Check detail" });
  expect(within(kept).getByText("Near")).toBeTruthy();
  fireEvent.pointerLeave(gift);
  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Check preview" })).toBeNull(),
  );
  expect(screen.getByRole("dialog", { name: "Check detail" })).toBeTruthy();
});

test("the map has no drawer: a check's card is beside its pin", async () => {
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Near, Available" }));
  await screen.findByRole("dialog", { name: "Check detail" });
  expect(screen.queryByRole("region", { name: "Check detail" })).toBeNull();
});

test("leaving the tab and coming back keeps the level, zoom and search", async () => {
  await open();
  const map = screen.getByRole("img", { name: "Map of Fake Field" });
  const box = () => map.getAttribute("viewBox");
  fireEvent.click(screen.getByRole("button", { name: "Zoom in" }));
  const zoomed = box();
  fireEvent.change(screen.getByLabelText("Filter checks"), {
    target: { value: "Far" },
  });
  cleanup();
  render(<MapTab />);
  const back = await screen.findByRole("img", { name: "Map of Fake Field" });
  expect(back.getAttribute("viewBox")).toBe(zoomed);
  expect(screen.getByLabelText("Filter checks")).toHaveProperty("value", "Far");
});

test("leaving the tab while following comes back to Link", async () => {
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Follow" }));
  await screen.findByRole("img", { name: "Map of Fake Keep" });
  cleanup();
  render(<MapTab />);
  await screen.findByRole("button", { name: "Following" });
  const map = await screen.findByRole("img", { name: "Map of Fake Keep" });
  expect(within(map).getByText("Link")).toBeTruthy();
});

test("the minimap follows Link at his age, and goes back to him once he moves", async () => {
  // The Map's own age setting doesn't reach it.
  useUi.setPath("mapAuto", false);
  render(
    <MapPanel state={state()} filter="map.filter" follow="following" bare />,
  );
  const map = await screen.findByRole("img", { name: "Map of Fake Keep" });
  expect(within(map).getByText("Link")).toBeTruthy();
  expect(screen.queryByLabelText("Age")).toBeNull();
  expect(screen.queryByRole("button", { name: /^Follow/ })).toBeNull();
  // Looked away from by hand, it stays while he stands still...
  fireEvent.click(
    screen.getByRole("button", { name: "Back to the world map" }),
  );
  await screen.findByRole("img", { name: "World map" });
  await new Promise((r) => setTimeout(r, 400));
  screen.getByRole("img", { name: "World map" });
  // ...and goes back to him once he moves.
  game.at = [9, 0, 7];
  await screen.findByRole("img", { name: "Map of Fake Keep" });
});

test("the minimap opens a check's card in its drawer, not over itself", async () => {
  useChecks.setState({
    loaded: true,
    id: 7,
    picked: null,
    rows: [row("4", "Fake Keep", "Deep")],
  });
  render(
    <MapPanel state={state()} filter="map.filter" follow="following" bare />,
  );
  await screen.findByRole("img", { name: "Map of Fake Keep" });
  fireEvent.click(await screen.findByRole("button", { name: /^Deep,/ }));
  await waitFor(() => expect(drawer.asked.at(-1)).toBe("4"));
  expect(screen.queryByRole("dialog")).toBeNull();
  // Closed from the drawer, the pick goes too.
  for (const hear of drawer.hear) hear({ payload: { hash: null } });
  await waitFor(() => expect(useChecks.getState().picked).toBeNull());
});

test("a kept level the map no longer has opens the world", async () => {
  useUi.setPath("map.follow", {
    mode: "off",
    level: { area: "FakeGone", age: 1, floor: null },
  });
  await open();
});

test("Follow starts off in the tab, and takes the map to Link once on", async () => {
  await open();
  expect(
    within(screen.getByRole("img", { name: "Map of Fake Field" })).queryByText(
      "Link",
    ),
  ).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Follow" }));
  await screen.findByRole("button", { name: "Following" });
  const map = await screen.findByRole("img", { name: "Map of Fake Keep" });
  expect(within(map).getByText("Link")).toBeTruthy();
  fireEvent.doubleClick(map);
  await screen.findByRole("button", { name: "Follow", pressed: false });
  expect(within(map).getByText("Link")).toBeTruthy();
});

test("a dungeon whose map Link hasn't found loses its floors, once Show is Mapped", async () => {
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Follow" }));
  const map = await screen.findByRole("img", { name: "Map of Fake Keep" });
  const floors = () =>
    [...map.querySelectorAll("image")].filter((i) =>
      i.getAttribute("href")?.includes("FakeKeep"),
    );
  expect(floors().length).toBeGreaterThan(0);
  settings();
  choose("Show", "Mapped");
  await screen.findByText("Map not found yet");
  expect(floors()).toEqual([]);
  expect(within(map).getByText("Link")).toBeTruthy();
});

test("an area Link hasn't been to shows only once Show is Visited", async () => {
  await open();
  settings();
  choose("Show", "Mapped");
  await waitFor(() => expect(screen.queryByText("Not visited yet")).toBeNull());
  choose("Show", "Visited");
  await screen.findByText("Not visited yet");
});

test("the search opens an area, and back walks each pane shown to the world", async () => {
  await open();
  const search = screen.getByRole("searchbox", { name: "Find an area" });
  expect(search.getAttribute("placeholder")).toBe("Fake Field");
  fireEvent.focus(search);
  fireEvent.change(search, { target: { value: "keep" } });
  expect(
    within(screen.getByRole("group", { name: "Areas" }))
      .getAllByRole("button")
      .map((o) => o.textContent),
  ).toEqual(["Fake KeepDungeon"]);
  fireEvent.keyDown(search, { key: "Enter" });
  await screen.findByRole("img", { name: "Map of Fake Keep" });
  fireEvent.click(screen.getByRole("button", { name: "Back to Fake Field" }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
  fireEvent.click(
    screen.getByRole("button", { name: "Back to the world map" }),
  );
  await screen.findByRole("img", { name: "World map" });
  expect(
    screen
      .getByRole("button", { name: "Back to the world map" })
      .hasAttribute("disabled"),
  ).toBe(true);
  expect(screen.queryByRole("button", { name: "World map" })).toBeNull();
});

test("the globe goes straight to the world, and back returns from it", async () => {
  await open();
  fireEvent.click(screen.getByRole("button", { name: "World map" }));
  await screen.findByRole("img", { name: "World map" });
  fireEvent.click(screen.getByRole("button", { name: "Back to Fake Field" }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
});

test("a dungeon's floors stack highest first, and the buttons zoom", async () => {
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Follow" }));
  await screen.findByRole("img", { name: "Map of Fake Keep" });
  const floors = within(screen.getByRole("group", { name: "Floor" }));
  expect(floors.getAllByRole("button").map((b) => b.textContent)).toEqual([
    "1F",
    "B1",
  ]);
  const map = screen.getByRole("img", { name: "Map of Fake Keep" });
  const width = () => Number(map.getAttribute("viewBox")?.split(" ")[2]);
  const whole = width();
  fireEvent.click(screen.getByRole("button", { name: "Zoom in" }));
  expect(width()).toBeCloseTo(whole / 1.5);
  fireEvent.click(screen.getByRole("button", { name: "Zoom out" }));
  expect(width()).toBeCloseTo(whole);
  screen.getByRole("button", { name: "Following" });
});

test("a back gesture goes back to the world map", async () => {
  await open();
  fireEvent.keyDown(window, { key: "ArrowLeft", altKey: true });
  await screen.findByRole("img", { name: "World map" });
  fireEvent.click(screen.getByRole("button", { name: /^Fake Field:/ }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
  fireEvent.mouseUp(window, { button: 3 });
  await screen.findByRole("img", { name: "World map" });
});

test("ages show in a dungeon too, and an area's missing age can't be picked", async () => {
  await open();
  const ages = () => within(screen.getByRole("group", { name: "Age" }));
  expect(
    ages().getByRole("button", { name: "Adult" }).hasAttribute("disabled"),
  ).toBe(true);
  fireEvent.click(screen.getByRole("button", { name: "Follow" }));
  await screen.findByRole("img", { name: "Map of Fake Keep" });
  expect(
    ages().getByRole("button", { name: "Adult" }).hasAttribute("disabled"),
  ).toBe(false);
});

test("Auto shows Link's age with Follow off, until an age is picked", async () => {
  game.child = false;
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: [row("1", "Fake Field", "Near")],
  });
  render(<MapTab />);
  await screen.findByRole("img", { name: "World map" });
  const ages = within(screen.getByRole("group", { name: "Age" }));
  const pressed = (name: string) =>
    ages.getByRole("button", { name }).getAttribute("aria-pressed");
  expect(pressed("Auto")).toBe("true");
  // An adult Link: the child-only field leaves the world map.
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: /^Fake Field:/ })).toBeNull(),
  );
  fireEvent.click(ages.getByRole("button", { name: "Child" }));
  await screen.findByRole("button", { name: /^Fake Field:/ });
  expect(useUi.getPath("mapAuto")).toBe(false);
  expect(pressed("Child")).toBe("true");
});

test("a place on the world map names itself in a tooltip", async () => {
  await open();
  fireEvent.click(
    screen.getByRole("button", { name: "Back to the world map" }),
  );
  await screen.findByRole("img", { name: "World map" });
  fireEvent.focus(screen.getByRole("button", { name: /^Fake Field:/ }));
  expect((await screen.findByRole("tooltip")).textContent).toBe(
    "Fake Field: 2 checks, 0 hints",
  );
});

test("the clock sits centred on the map's bottom edge", async () => {
  await open();
  const clock = await screen.findByText("14:32");
  expect(clock.querySelector(".lucide-sun")).toBeTruthy();
  const row = clock.parentElement;
  expect(row?.className).toContain("bottom-3");
  expect(row?.className).toContain("left-1/2");
});

test("the map draws on the theme until a background is picked", async () => {
  await open();
  const on = () =>
    screen.getByRole("img", { name: "Map of Fake Field" }).parentElement?.style
      .background;
  expect(on()).toBe("");
  settings();
  fireEvent.click(await screen.findByRole("button", { name: "Magenta" }));
  expect(on()).toBe("rgb(255, 0, 255)");
  expect(useUi.getState().mapBackground).toBe("#ff00ff");
  fireEvent.click(screen.getByRole("button", { name: "Follow the theme" }));
  expect(on()).toBe("");
  expect(useUi.getState().mapBackground).toBeNull();
});

test("the age picked leaves out checks only the other age can get", async () => {
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: [row("4", "Fake Keep", "Deep", { age: "Adult" })],
  });
  render(<MapTab />);
  fireEvent.click(await screen.findByRole("button", { name: "Follow" }));
  await screen.findByRole("img", { name: "Map of Fake Keep" });
  const ages = within(screen.getByRole("group", { name: "Age" }));
  fireEvent.click(ages.getByRole("button", { name: "Child" }));
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: /^Deep,/ })).toBeNull(),
  );
  fireEvent.click(ages.getByRole("button", { name: "Adult" }));
  await screen.findByRole("button", { name: /^Deep,/ });
});

test("clicking a hovered pin keeps its card open, first time", async () => {
  useChecks.setPath("picked", null);
  await open();
  const near = screen.getByRole("button", { name: "Near, Available" });
  fireEvent.pointerEnter(near);
  await screen.findByRole("dialog", { name: "Check preview" });
  // A real click, as Radix sees it: the press lands outside the card.
  fireEvent.pointerDown(near);
  fireEvent.mouseDown(near);
  fireEvent.focus(near);
  fireEvent.pointerUp(near);
  fireEvent.mouseUp(near);
  fireEvent.click(near);
  fireEvent.pointerLeave(near);
  await new Promise((r) => setTimeout(r, 400));
  const card = screen.getByRole("dialog", { name: "Check detail" });
  expect(
    within(card).getByRole("button", { name: "Close check detail" }),
  ).toBeTruthy();
});

test("the list beside the map has this map's checks, then those off it", async () => {
  await open();
  const list = within(
    screen.getByRole("region", { name: "Checks on the map" }),
  );
  const here = within(list.getByRole("list", { name: "Here" }));
  expect(here.getAllByRole("button").map((b) => b.textContent)).toEqual([
    "Near",
    "Far",
  ]);
  const off = within(list.getByRole("list", { name: "Not on the map" }));
  expect(off.getAllByRole("button").map((b) => b.textContent)).toEqual([
    "Gift",
  ]);
  fireEvent.change(list.getByRole("textbox", { name: "Filter checks" }), {
    target: { value: "fa" },
  });
  expect(here.getAllByRole("button").map((b) => b.textContent)).toEqual([
    "Far",
  ]);
  expect(list.getByRole("heading", { name: "On the map (1)" })).toBeTruthy();
  // No check off the map matches: its section goes.
  expect(list.queryByRole("list", { name: "Not on the map" })).toBeNull();
});

test("a map error leaves the page's frame alone", async () => {
  await open();
  const before = drawn.frames;
  act(() => useMap.setState({ error: "Fake map failure" }));
  expect(await screen.findByText(/Fake map failure/)).toBeTruthy();
  expect(drawn.frames).toBe(before);
});
