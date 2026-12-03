import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { row } from "@/checks/fixture";
import { state } from "@/map/fixture";
import { MapTab } from "@/map/map-tab";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { useUi } from "@/stores/ui";

vi.mock("@/bindings", () => ({
  commands: {
    mapState: () => Promise.resolve({ status: "ok", data: state() }),
    mapHere: () => Promise.resolve({ status: "error", error: "no game" }),
    mapUnseen: () =>
      Promise.resolve({
        status: "ok",
        data: { unmapped: [], unvisited: [] },
      }),
    checksDetails: () =>
      Promise.resolve({
        status: "ok",
        data: { needs: [], missing: [], ways_in: [] },
      }),
  },
  events: {},
}));

afterEach(() => {
  cleanup();
  useUi.setPath("mapDev", false);
  useConfig.setPath("config.dev_tools", false);
});

/** The Map tab on the world map, Developer Tools `on`. */
async function open(on: boolean) {
  useConfig.setPath("config.dev_tools", on);
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: [row("1", "Fake Field", "Near", { status: "in_logic" })],
  });
  render(<MapTab />);
  await screen.findByRole("img", { name: "World map" });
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
