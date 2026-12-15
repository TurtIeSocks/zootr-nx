import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { Sidebar } from "@/shell/sidebar";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { ROUTE, useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { useSeeds } from "@/stores/seeds";
import { runRow } from "@/test/fixtures";

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tauri-apps/api/webviewWindow", () => ({
  WebviewWindow: { getByLabel: async () => null },
}));

vi.mock("@/features/runs", async (original) => ({
  ...(await original<typeof import("@/features/runs")>()),
  RunProgressMark: () => null,
}));

/** How often the sidebar's own frame drew: the app menu sits in it and
 * draws whenever it does. */
const drawn = vi.hoisted(() => ({ frame: 0 }));
vi.mock("@/shell/app-menu", () => ({
  AppMenu: () => {
    drawn.frame++;
    return null;
  },
}));

beforeEach(() => {
  useSeeds.setPath("status", { game: true, targets: [] });
  drawn.frame = 0;
});

afterEach(() => {
  cleanup();
  useRoute.setState(ROUTE);
  useRuns.setState({ rows: [], loaded: false });
  useChecks.setState({ id: null, done: 0, total: 0 });
  useConfig.setPath("config.dev_tools", false);
});

test("opening a run changes the nav, not the sidebar's frame", () => {
  const mine = runRow({ id: "mine", name: "Mine" }, { state: "started" });
  useRuns.setState({ rows: [mine], loaded: true });
  render(<Sidebar />);
  expect(screen.queryByText("Mine")).toBeNull();
  const before = drawn.frame;
  act(() => useRoute.setState({ ...ROUTE, tab: "Play", run: "mine" }));
  expect(screen.getByText("Mine")).toBeTruthy();
  expect(drawn.frame - before).toBe(0);
});

test("the checks count changing draws the count, not the sidebar's frame", () => {
  const mine = runRow({ id: "mine", name: "Mine" }, { state: "started" });
  useRuns.setState({ rows: [mine], loaded: true });
  useRoute.setState({ ...ROUTE, tab: "Checks", run: "mine" });
  useChecks.setState({ id: 7, done: 1, total: 10 });
  render(<Sidebar />);
  const before = drawn.frame;
  act(() => useChecks.setState({ done: 2 }));
  expect(screen.getByText("2/10")).toBeTruthy();
  expect(drawn.frame - before).toBe(0);
});

test("the Dev map shows outside a run, only while Developer Tools are on", () => {
  render(<Sidebar />);
  expect(screen.queryByText("Dev map")).toBeNull();
  expect(screen.queryByText("Developer")).toBeNull();
  expect(screen.getByText("Defaults")).toBeTruthy();
  act(() => useConfig.setPath("config.dev_tools", true));
  expect(screen.getByText("Developer")).toBeTruthy();
  expect(screen.getByText("Dev map")).toBeTruthy();
  act(() => useConfig.setPath("config.dev_tools", false));
  expect(screen.queryByText("Dev map")).toBeNull();
  expect(screen.queryByText("Developer")).toBeNull();
});

test("a run's tracker never lists the Dev map", () => {
  const mine = runRow({ id: "mine", name: "Mine" }, { state: "started" });
  useRuns.setState({ rows: [mine], loaded: true });
  useRoute.setState({ ...ROUTE, tab: "Play", run: "mine" });
  useConfig.setPath("config.dev_tools", true);
  render(<Sidebar />);
  expect(screen.getByText("Spoiler Log")).toBeTruthy();
  expect(screen.queryByText("Dev map")).toBeNull();
});
