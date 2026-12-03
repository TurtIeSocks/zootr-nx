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
import { row } from "@/checks/fixture";
import { state } from "@/map/fixture";
import { MapTab } from "@/map/map-tab";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { useMap } from "@/stores/map";
import { useUi } from "@/stores/ui";

vi.mock("@/bindings", async () => {
  const { row } = await import("@/checks/fixture");
  const { pin } = await import("@/map/fixture");
  // Every pinnable check: the seed's two, and one it didn't deal.
  const every = ["Near", "Far", "Off"].map((name, i) => ({
    spot: row(String(i + 1), "Fake Field", name).spot,
    pin: pin(String(i + 1), "FakeField_Child", 10 + i * 20, 10),
  }));
  return {
    commands: {
      mapState: () => Promise.resolve({ status: "ok", data: state() }),
      mapHere: () => Promise.resolve({ status: "error", error: "no game" }),
      mapUnseen: () =>
        Promise.resolve({
          status: "ok",
          data: { unmapped: [], unvisited: ["FakeField"] },
        }),
      plandoPins: () =>
        Promise.resolve({
          status: "ok",
          data: {
            spots: every.map((e) => e.spot),
            pins: every.map((e) => e.pin),
          },
        }),
      checksDetails: () =>
        Promise.resolve({
          status: "ok",
          data: { needs: [], missing: [], ways_in: [] },
        }),
    },
    events: {},
  };
});

afterEach(() => {
  cleanup();
  useUi.setPath("mapDev", false);
  useUi.setPath("checks.filter", "all");
  useUi.setPath("checks.spoilers", false);
  useUi.setPath("mapReveal", "all");
  useConfig.setPath("config.dev_tools", false);
  useMap.setState({ state: state() });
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
  await screen.findByRole("button", { name: "Fake Field" });
  await field();
  expect(screen.getByRole("button", { name: "Near, Available" })).toBeTruthy();
  expect(
    screen.getByRole("button", { name: "Far, Needs 1 item" }),
  ).toBeTruthy();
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

test("in dev mode a card shows what its check holds and lacks, spoilers off", async () => {
  await open(true);
  await field();
  fireEvent.click(screen.getByRole("button", { name: "Near, Available" }));
  let card = await screen.findByRole("dialog", { name: "Check detail" });
  expect(within(card).queryByText("Holds:")).toBeNull();
  expect(within(card).queryByText("To find:")).toBeNull();
  act(() => useUi.setPath("mapDev", true));
  card = await screen.findByRole("dialog", { name: "Check detail" });
  await within(card).findByText("Holds:");
  expect(within(card).getByText("Item in Near")).toBeTruthy();
  expect(within(card).getByText("To find:")).toBeTruthy();
  expect(within(card).getByText("Lacks:")).toBeTruthy();
});

test("with no seed, dev mode shows every check with no status", async () => {
  await open(true);
  act(() => {
    useChecks.setState({ id: null, rows: [], doors: [] });
    useMap.setState({ state: state({ id: null, pins: [] }) });
  });
  await screen.findByRole("heading", { name: "No seed is installed" });
  act(() => useUi.setPath("mapDev", true));
  await screen.findByRole("img", { name: "World map" });
  await field();
  await screen.findByRole("button", { name: "Near, not dealt" });
  expect(screen.getByRole("button", { name: "Off, not dealt" })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Near, not dealt" }));
  const card = await screen.findByRole("dialog", { name: "Check detail" });
  expect(within(card).getByText(/No seed is installed/)).toBeTruthy();
});
