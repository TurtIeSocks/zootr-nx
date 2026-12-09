import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import type { ChecksState } from "@/bindings";
import { ChecksView } from "@/checks/checks-view";
import { row } from "@/checks/fixture";
import { PanelPage } from "@/shell/page-header";
import { useChecks } from "@/stores/checks";

afterEach(cleanup);

// jsdom has no layout, so this holds the classes that make the list the one
// scroller: an absolute `sr-only` label in a row is placed against the
// nearest positioned ancestor, and with none that is the window, whose
// scrollbar then grows with the list.
const positioned = (el: Element | null) => el?.classList.contains("relative");

test("a panel page holds its absolutely placed content inside it", () => {
  render(<PanelPage>body</PanelPage>);
  expect(positioned(screen.getByText("body"))).toBe(true);
});

test("the checks list scrolls on its own, a positioned container", () => {
  const state: ChecksState = {
    id: 7,
    rows: [row("1", "Kokiri Forest", "Front left", { age: "Child" })],
    doors: [],
    start: [],
    stones: [],
    elsewhere: [],
  };
  useChecks.setState({ ...state, loaded: true });
  render(<ChecksView />);
  const list = screen.getByRole("table").parentElement;
  expect(list?.classList.contains("overflow-auto")).toBe(true);
  expect(positioned(list)).toBe(true);
});
