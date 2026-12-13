import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { CheckList } from "@/routes/checks/check-list";
import { Checks } from "@/routes/checks/checks";
import { row } from "@/routes/checks/fixture";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";
import { virtual } from "@/test/virtual";

/** How often the page's frame drew. */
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

/** How often the list worked its areas out. */
const worked = vi.hoisted(() => ({ areas: 0 }));
vi.mock("@/lib/checks/rows", async (original) => {
  const real = await original<typeof import("@/lib/checks/rows")>();
  return {
    ...real,
    areas: (...args: Parameters<typeof real.areas>) => {
      worked.areas++;
      return real.areas(...args);
    },
  };
});

afterEach(() => {
  cleanup();
  useUi.setPath("checks.folds", {});
  useChecks.setPath("error", undefined);
});

test("an error on the loaded checks shows without the page's frame drawing again", () => {
  useChecks.setState({
    id: 7,
    rows: [row("1", "Kokiri Forest", "Front left")],
    doors: [],
    start: [],
    stones: [],
    elsewhere: [],
    loaded: true,
  });
  render(<Checks />, virtual);
  const before = drawn.frames;
  // The counter sees a draw at all.
  expect(before).toBeGreaterThan(0);
  act(() => useChecks.setPath("error", "the backend went away"));
  expect(screen.getByText("the backend went away")).toBeTruthy();
  expect(drawn.frames).toBe(before);
});

test("folding an area does not work the sections out again", () => {
  useChecks.setState({
    id: 7,
    rows: [
      row("1", "Kokiri Forest", "Front left"),
      row("2", "Kokiri Forest", "Front right"),
      row("3", "Lost Woods", "Stump"),
    ],
    doors: [],
    start: [],
    stones: [],
    elsewhere: [],
    loaded: true,
  });
  render(<CheckList />, virtual);
  const before = worked.areas;
  // The counter sees a call at all.
  expect(before).toBeGreaterThan(0);
  act(() => useUi.setPath("checks.folds", { "Kokiri Forest": true }));
  expect(worked.areas).toBe(before);
});
