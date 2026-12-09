import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { Topbar } from "@/shell/page-header";
import { ROUTE, useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { useShell } from "@/stores/shell";
import { runRow } from "@/test/fixtures";

afterEach(() => {
  cleanup();
  useRoute.setState(ROUTE);
  useRuns.setState({ rows: [], loaded: false });
  useShell.setPath("find", false);
});

const crumbs = () =>
  screen.getByRole("list", { name: "Breadcrumb" }).querySelectorAll("li");

test("inside a run every part but the last is a button to its place", () => {
  useRuns.setState({
    rows: [runRow({ name: "Kakariko rush" }, { state: "started" })],
    loaded: true,
  });
  useRoute.setState({ ...ROUTE, tab: "Checks", run: "fake-run" });
  render(<Topbar />);
  expect([...crumbs()].map((c) => c.textContent)).toEqual([
    "Playthroughs",
    "Kakariko rush",
    "Checks",
  ]);
  // The page showing is text, not a button.
  expect(screen.queryByRole("button", { name: "Checks" })).toBeNull();
  expect(crumbs()[2]?.getAttribute("aria-current")).toBe("page");

  fireEvent.click(screen.getByRole("button", { name: "Kakariko rush" }));
  expect(useRoute.getState()).toMatchObject({ tab: "Play", run: "fake-run" });

  useRoute.setState({ ...ROUTE, tab: "Checks", run: "fake-run" });
  fireEvent.click(screen.getByRole("button", { name: "Playthroughs" }));
  expect(useRoute.getState()).toMatchObject({ tab: "Play", run: null });
});

test("outside a run the group before a page opens the group's first page", () => {
  useRoute.setState({ ...ROUTE, tab: "Settings", section: "targets" });
  render(<Topbar />);
  fireEvent.click(screen.getByRole("button", { name: "App" }));
  expect(useRoute.getState()).toMatchObject({
    tab: "Settings",
    section: "settings",
    run: null,
  });
});

test("search is one 200px button, alone on the right, with no report a bug", () => {
  render(<Topbar />);
  const search = screen.getByRole("button", { name: "Search" });
  expect(search.className).toContain("w-[200px]");
  expect(screen.queryByRole("button", { name: /Report a bug/ })).toBeNull();
  fireEvent.click(search);
  expect(useShell.getState().find).toBe(true);
});
