import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { CheckList } from "@/routes/checks/check-list";
import { row } from "@/routes/checks/fixture";
import { FoldAll } from "@/routes/checks/fold-all";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";
import { virtual } from "@/test/virtual";

/** How often the list worked out its areas: its work per change. */
const derived = vi.hoisted(() => ({ calls: 0 }));
vi.mock("@/lib/checks/rows", async (original) => {
  const real = await original<typeof import("@/lib/checks/rows")>();
  return {
    ...real,
    areas: (...args: Parameters<typeof real.areas>) => {
      derived.calls++;
      return real.areas(...args);
    },
  };
});

afterEach(() => {
  cleanup();
  useUi.setPath("checks", {
    query: "",
    filter: "all",
    known: "all",
    sort: "area",
    folds: {},
  });
});

test("Expand all and Collapse all don't work out the areas themselves", () => {
  useChecks.setState({
    rows: [
      row("1", "Fake Woods", "Woods chest"),
      row("2", "Fake Lake", "Lake chest"),
    ],
    loaded: true,
    id: 7,
  });
  render(
    <>
      <FoldAll />
      <CheckList />
    </>,
    virtual,
  );
  expect(screen.getByText("Woods chest")).toBeTruthy();
  const before = derived.calls;
  act(() => useUi.setPath("checks.query", "chest"));
  act(() => useUi.setPath("checks.query", "hest"));
  // Once each, by the list: the buttons only read them when clicked.
  expect(derived.calls - before).toBe(2);
  fireEvent.click(screen.getByRole("button", { name: "Collapse all" }));
  expect(screen.queryByText("Woods chest")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Expand all" }));
  expect(screen.getByText("Woods chest")).toBeTruthy();
});
