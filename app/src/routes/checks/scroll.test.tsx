import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import type { ChecksState } from "@/bindings";
import { PanelPage } from "@/components/page-header";
import { Checks } from "@/routes/checks/checks";
import { row } from "@/routes/checks/fixture";
import { useChecks } from "@/stores/checks";
import { virtual } from "@/test/virtual";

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
    unreached: [[], []],
  };
  useChecks.setState({ ...state, loaded: true });
  render(<Checks />, virtual);
  // The virtual list scrolls itself, a viewport between it and the table.
  const list = screen.getByRole("table").closest<HTMLElement>(".relative");
  expect(list?.style.overflowY).toBe("auto");
  expect(positioned(list)).toBe(true);
});
