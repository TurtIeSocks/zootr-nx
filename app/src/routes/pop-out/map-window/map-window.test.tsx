import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { MapState } from "@/bindings";
import { MapWindow } from "@/routes/pop-out/map-window/map-window";
import { useMap } from "@/stores/map";

/** How many times the window drew its map's box. */
const frame = vi.hoisted(() => ({ draws: 0 }));

vi.mock("@/features/map-view", () => ({
  MapPanel: () => {
    frame.draws += 1;
    return <p>Fake map</p>;
  },
}));
vi.mock("@/stores/checks", async (actual) => ({
  ...(await actual<typeof import("@/stores/checks")>()),
  init: () => Promise.resolve(),
}));
vi.mock("@/stores/config", async (actual) => ({
  ...(await actual<typeof import("@/stores/config")>()),
  init: () => Promise.resolve(),
}));
vi.mock("@/stores/items", async (actual) => ({
  ...(await actual<typeof import("@/stores/items")>()),
  init: () => Promise.resolve(),
}));
vi.mock("@/stores/map", async (actual) => ({
  ...(await actual<typeof import("@/stores/map")>()),
  init: () => Promise.resolve(),
}));
vi.mock("@/stores/seeds", async (actual) => ({
  ...(await actual<typeof import("@/stores/seeds")>()),
  init: () => Promise.resolve(),
}));

afterEach(() => {
  cleanup();
  frame.draws = 0;
  useMap.setState({ loaded: false, state: null, error: undefined });
});

test("the window shows nothing until the map is loaded", () => {
  const { container } = render(<MapWindow />);
  expect(container.firstChild).toBeNull();
});

test("a change of the map store's other fields doesn't draw the window's frame", async () => {
  useMap.setState({ state: {} as MapState });
  render(<MapWindow />);
  await screen.findByText("Fake map");
  const before = frame.draws;
  act(() => {
    useMap.setState({ loaded: true, error: "Fake failure" });
  });
  expect(frame.draws).toBe(before);
});
