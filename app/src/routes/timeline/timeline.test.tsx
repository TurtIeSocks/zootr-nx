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
import type { Timeline as Loaded, Moment } from "@/bindings";
import { Timeline } from "@/routes/timeline/timeline";
import { useChecks } from "@/stores/checks";
import { useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { useSeeds } from "@/stores/seeds";
import { useUi } from "@/stores/ui";
import { runRow, summary } from "@/test/fixtures";

const check = (time: number | null, name: string, item: string): Moment => ({
  time,
  what: {
    kind: "check",
    hash: name,
    name,
    area_name: "Fake Area",
    item_name: item,
    got: { kind: "trap" },
  },
});

const area = (
  time: number,
  area_name: string,
  age: "Child" | "Adult" | null = "Child",
): Moment => ({ time, what: { kind: "area", area_name, age } });

const backend = {
  timeline: { untimed: [], moments: [] } as Loaded,
  asked: [] as number[],
  visit: undefined as (() => void) | undefined,
};

vi.mock("@/bindings", () => ({
  events: {
    visitEvent: {
      listen: (heard: () => void) => {
        backend.visit = heard;
        return Promise.resolve(() => {
          backend.visit = undefined;
        });
      },
    },
  },
  commands: {
    timeline: (id: number) => {
      backend.asked.push(id);
      return Promise.resolve({ status: "ok", data: backend.timeline });
    },
  },
}));

/** How often the page's frame drew: it draws with the timeline's own
 * component, which the area switch must leave alone. */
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

const seed = summary({ id: 7 });

/** Shows the page for the installed seed, once its timeline loads. */
async function show(timeline: Loaded, asks = 7) {
  backend.timeline = timeline;
  backend.asked = [];
  useSeeds.setPath("history", {
    installed: seed,
    entries: [seed],
    ap_refresh: false,
  });
  render(<Timeline />);
  await waitFor(() => expect(backend.asked).toEqual([asks]));
}

afterEach(() => {
  cleanup();
});

test("checks and area loads read in order, each with its time since the first", async () => {
  await show({
    untimed: [],
    moments: [
      area(1000, "Fake Hill"),
      check(1090, "Fake Chest", "Fake Item A"),
      area(1100, "Fake Dungeon", null),
    ],
  });
  await screen.findByText("Fake Item A");
  const rows = screen.getAllByRole("listitem").map((li) => li.textContent);
  expect(rows).toHaveLength(3);
  expect(rows[0]).toContain("Fake Hill (child)");
  expect(rows[0]).toContain("0:00:00");
  expect(rows[1]).toContain("Fake Item A");
  expect(rows[1]).toContain("Fake Chest · Fake Area");
  expect(rows[1]).toContain("0:01:30");
  expect(rows[2]).toContain("Fake Dungeon");
  expect(rows[2]).not.toContain("(");
  expect(screen.getByText(/1 check/)).toBeTruthy();
  expect(screen.getByText(/0:01:40 played/)).toBeTruthy();
});

test("a break shows between two moments, and its time is out of the elapsed ones", async () => {
  await show({
    untimed: [],
    moments: [
      check(0, "Fake One", "Fake Item A"),
      check(60, "Fake Two", "Fake Item B"),
      check(60 + 7800, "Fake Three", "Fake Item C"),
    ],
  });
  await screen.findByText("Fake Item C");
  const rows = screen.getAllByRole("listitem").map((li) => li.textContent);
  expect(rows).toHaveLength(4);
  expect(rows[2]).toBe("Break, 2 h 10 m");
  expect(rows[3]).toContain("0:01:00");
  expect(screen.getByText(/0:01:00 played/)).toBeTruthy();
});

test("the checks done before tracking fold above the list, closed", async () => {
  await show({
    untimed: [
      check(null, "Fake Old", "Fake Item Old"),
      check(null, "Fake Older", "Fake Item Older"),
    ],
    moments: [check(10, "Fake New", "Fake Item New")],
  });
  const fold = await screen.findByRole("button", {
    name: /Before tracking \(2\)/,
  });
  expect(fold.getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(fold);
  expect(fold.getAttribute("aria-expanded")).toBe("true");
  expect(screen.getByText(/3 checks/)).toBeTruthy();
});

test("the area switch hides the area loads and keeps the checks", async () => {
  await show({
    untimed: [],
    moments: [area(0, "Fake Hill"), check(30, "Fake One", "Fake Item A")],
  });
  await screen.findByText("Fake Item A");
  expect(screen.getAllByRole("listitem")).toHaveLength(2);
  fireEvent.click(screen.getByRole("switch", { name: "Area loads" }));
  expect(useUi.getState().timeline.areas).toBe(false);
  const rows = screen.getAllByRole("listitem");
  expect(rows).toHaveLength(1);
  expect(within(rows[0] as HTMLElement).getByText("Fake Item A")).toBeTruthy();
  // The first moment was the area, so the check keeps its time since it.
  expect(rows[0]?.textContent).toContain("0:00:30");
});

test("the page loads again when a check comes in", async () => {
  await show({ untimed: [], moments: [] });
  backend.timeline = {
    untimed: [],
    moments: [check(5, "Fake A", "Fake Item A")],
  };
  act(() => useChecks.setPath("done", 1));
  await screen.findByText("Fake Item A");
  expect(backend.asked).toEqual([7, 7]);
  expect(screen.getAllByRole("listitem")).toHaveLength(1);
});

test("the page loads again when Link arrives in a new area", async () => {
  await show({ untimed: [], moments: [] });
  backend.timeline = { untimed: [], moments: [area(5, "Fake Hill")] };
  act(() => backend.visit?.());
  await screen.findByText(/Fake Hill/);
  expect(backend.asked).toEqual([7, 7]);
});

test("in a run, its seed's timeline shows only while it's the one playing", async () => {
  backend.asked = [];
  const row = runRow({ seed: "9", target: "Emu" }, { state: "started" });
  useRuns.setState({ loaded: true, rows: [row] });
  useRoute.setPath("run", row.run.id);
  const target = { name: "Emu", app: true, mod_dir: true, running: true };
  useSeeds.setPath("status", {
    game: true,
    targets: [{ ...target, run: "other-run" }],
  });
  render(<Timeline />);
  expect(screen.getByText("Play this run to see it live.")).toBeTruthy();
  act(() =>
    useSeeds.setPath("status", {
      game: true,
      targets: [{ ...target, run: row.run.id }],
    }),
  );
  await waitFor(() => expect(backend.asked).toEqual([9]));
  expect(screen.queryByText("Play this run to see it live.")).toBeNull();
  useRoute.setPath("run", null);
});

test("the area switch draws the lines and the count, not the page around them", async () => {
  await show({
    untimed: [],
    moments: [area(1000, "Fake Hill"), check(1090, "Fake Chest", "Fake Item")],
  });
  await screen.findByText("Fake Hill (child)");
  const before = drawn.frames;
  // The counter sees a draw at all.
  expect(before).toBeGreaterThan(0);
  fireEvent.click(screen.getByRole("switch", { name: "Area loads" }));
  expect(screen.queryByText("Fake Hill (child)")).toBeNull();
  expect(drawn.frames - before).toBe(0);
});
