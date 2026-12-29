import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { DevClears, DevLogic } from "@/bindings";
import { TooltipProvider } from "@/components/ui/tooltip";
import { ClearButton } from "@/features/map-view/clear-button";
import { staying, taken } from "@/features/map-view/clear-map";
import { OFF } from "@/features/map-view/dev-view";
import { field, state } from "@/features/map-view/fixture";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { roomKey } from "@/features/map-view/rooms-data";
import { type Level, WORLD } from "@/lib/map/levels";
import { RequestProvider } from "@/lib/request-provider";
import { toast, toasts } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import type { ClearedMap } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

const answers = vi.hoisted(() => ({
  clears: vi.fn(),
  clear: vi.fn(),
  undo: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: {
    devClears: answers.clears,
    devClearMaps: answers.clear,
    devUndo: answers.undo,
  },
}));

const TAKES: DevClears = {
  zones: 36,
  drawn: 4,
  links: 19,
  reviewed: 2,
  drafts: 0,
  fetched: 0,
  locks: 3,
  shapes: 0,
  grottos: 0,
  regions: ["Fake den"],
};

/** The field's two maps: what a clear of each takes. */
const CHILD: DevClears = {
  zones: 21,
  drawn: 1,
  links: 9,
  reviewed: 0,
  drafts: 0,
  fetched: 0,
  locks: 0,
  shapes: 0,
  grottos: 3,
  regions: ["Fake bank"],
};
const ADULT: DevClears = {
  ...CHILD,
  zones: 20,
  drawn: 0,
  links: 5,
  regions: [],
};

const of = (takes: DevClears, age: ClearedMap["age"] = null): ClearedMap => ({
  map: "FakeMap",
  age,
  takes,
});

const ok = (data: unknown) => ({ status: "ok", data });
const logic = (version: number) => ({ version }) as DevLogic;

const FIELD: Level = { area: "FakeField", age: 0, floor: null };
const KEEP: Level = { area: "FakeKeep", age: 0, floor: "1F" };

/** The button on the map at `level`, in dev mode unless `on` says. */
function show(level: Level, on = true) {
  const panel = createPanel({
    state: state({
      areas: [
        field({ maps: ["FakeField_Child", "FakeField_Adult"] }),
        ...state().areas.slice(1),
      ],
    }),
    level,
    dev: { ...OFF, on, logic: logic(7) },
  });
  render(
    <TooltipProvider>
      <PanelContext value={panel}>
        <RequestProvider>
          <ClearButton />
        </RequestProvider>
      </PanelContext>
    </TooltipProvider>,
  );
  return panel;
}

const button = () => screen.getByRole("button", { name: "Clear the zones" });

/** Clears the map shown, through the dialog. */
async function clear() {
  fireEvent.click(button());
  fireEvent.click(await screen.findByRole("button", { name: "Clear" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
}

beforeEach(() => {
  answers.clears.mockResolvedValue(ok(TAKES));
  answers.clear.mockResolvedValue(ok(9));
  answers.undo.mockResolvedValue(ok({ edit: 1, what: "clear", version: 9 }));
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  for (const t of toasts()) toast.dismiss(t.id);
  useChecks.setState({ picked: null });
  useShell.setPath("pages", undefined);
  useUi.setState({ mapClearBoth: false });
});

test("the world map has nothing to clear", () => {
  show(WORLD);
  fireEvent.click(button());
  expect(answers.clears).not.toHaveBeenCalled();
});

test("what goes, in words", () => {
  expect(taken([of(TAKES)])).toBe(
    "36 zones, 4 of them drawn, and 19 links inside them, 2 reviewed",
  );
  expect(taken([of({ ...TAKES, zones: 1, drawn: 0, reviewed: 0 })])).toBe(
    "1 zone and 19 links inside them",
  );
  expect(taken([of({ ...TAKES, drafts: 3 })])).toBe(
    "36 zones, 4 of them drawn, and 19 links inside them, 2 reviewed, 3 more unreviewed drafts",
  );
  expect(taken([of({ ...TAKES, reviewed: 0, fetched: 1 })])).toBe(
    "36 zones, 4 of them drawn, and 19 links inside them, 1 check fetched from afar",
  );
  expect(taken([of({ ...TAKES, reviewed: 0, shapes: 2 })])).toBe(
    "36 zones, 4 of them drawn, and 19 links inside them, and the shapes of 2 that stay",
  );
});

test("what stays, each with why, and with its age when there are two", () => {
  expect(staying([of(CHILD, "child")])).toEqual([
    { what: "3 grottos", why: "a place of its own" },
    { what: "Fake bank", why: "logic rules use its name" },
  ]);
  const both = [of(CHILD, "child"), of(ADULT, "adult")];
  expect(staying(both).map((s) => s.what)).toEqual([
    "3 grottos (both ages)",
    "Fake bank (child)",
  ]);
});

test("the dialog says what goes and what stays, and Cancel clears nothing", async () => {
  show(KEEP);
  fireEvent.click(button());
  const dialog = await screen.findByRole("dialog");
  expect(dialog.textContent).toContain("Clear Fake Keep");
  expect(dialog.textContent).toContain(taken([of(TAKES)]));
  expect(dialog.textContent).toContain("Fake denlogic rules use its name");
  expect(dialog.textContent).toContain("3 locked doors inside a single room");
  // A dungeon has one map for both ages.
  expect(screen.queryByRole("checkbox")).toBeNull();
  expect(answers.clears).toHaveBeenCalledTimes(1);
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(answers.clear).not.toHaveBeenCalled();
});

/** Answers for the field's maps, the adult's as `adult`. */
const river = (adult: unknown) =>
  answers.clears.mockImplementation(async (map: string) =>
    map === "FakeField_Child" ? ok(CHILD) : adult,
  );

const alsoAdult = () =>
  screen.findByRole("checkbox", {
    name: "Also clear the adult map (20 zones)",
  });

test("the other age is left alone until it's ticked, and then both go in one clear", async () => {
  river(ok(ADULT));
  show(FIELD);
  await clear();
  expect(answers.clear).toHaveBeenLastCalledWith(["FakeField_Child"]);
  expect(toasts().at(-1)?.text).toBe(
    "Cleared Fake Field (child). Stays: 3 grottos, a place of its own; Fake bank, logic rules use its name",
  );

  fireEvent.click(button());
  fireEvent.click(await alsoAdult());
  const dialog = screen.getByRole("dialog");
  expect(dialog.textContent).toContain(
    "41 zones, 1 of them drawn, and 14 links inside them",
  );
  expect(dialog.textContent).toContain("3 grottos (both ages)");
  fireEvent.click(screen.getByRole("button", { name: "Clear" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(answers.clear).toHaveBeenLastCalledWith([
    "FakeField_Child",
    "FakeField_Adult",
  ]);
  expect(answers.clear).toHaveBeenCalledTimes(2);
  const said = toasts().map((t) => t.text);
  expect(said).toContainEqual(
    expect.stringContaining("Cleared Fake Field (both ages)"),
  );
});

test("the tick is there the next time it's asked", async () => {
  river(ok(ADULT));
  show(FIELD);
  fireEvent.click(button());
  fireEvent.click(await alsoAdult());
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  fireEvent.click(button());
  expect((await alsoAdult()).getAttribute("aria-checked")).toBe("true");
});

test.each([
  ["has nothing to clear", ok({ ...ADULT, zones: 0, links: 0 })],
  ["has no rooms", { status: "error", error: "FakeField_Adult has no rooms" }],
])(
  "an other age that %s isn't offered or cleared, ticked or not",
  async (_, adult) => {
    river(adult);
    useUi.setState({ mapClearBoth: true });
    show(FIELD);
    fireEvent.click(button());
    await screen.findByRole("dialog");
    expect(screen.queryByRole("checkbox")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Clear" }));
    await waitFor(() => expect(answers.clear).toHaveBeenCalled());
    expect(answers.clear).toHaveBeenCalledWith(["FakeField_Child"]);
  },
);

test("a map with nothing to clear says so and asks nothing", async () => {
  answers.clears.mockResolvedValue(
    ok({ ...TAKES, zones: 0, drawn: 0, links: 0, reviewed: 0 }),
  );
  show(KEEP);
  fireEvent.click(button());
  await waitFor(() => expect(toasts()).toHaveLength(1));
  expect(toasts()[0]?.text).toContain("nothing to clear");
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a clear closes a zone's card and offers its undo", async () => {
  const panel = show(KEEP);
  const zone = roomKey({ map: "FakeKeep", room: 3, part: "b" });
  act(() => useChecks.setState({ picked: zone }));
  await clear();
  expect(answers.clear).toHaveBeenCalledWith(["FakeKeep"]);
  expect(useChecks.getState().picked).toBeNull();
  const [done] = toasts();
  expect(done?.lasting).toBe(true);
  // The clear's own version leaves the undo, as does one read midway.
  act(() => panel.setState({ dev: { ...OFF, on: true, logic: logic(8) } }));
  act(() => panel.setState({ dev: { ...OFF, on: true, logic: logic(9) } }));
  expect(toasts()).toHaveLength(1);
  done?.action?.run();
  await waitFor(() => expect(answers.undo).toHaveBeenCalledWith(false));
});

test("the next edit takes the undo away", async () => {
  const panel = show(KEEP);
  await clear();
  expect(toasts()).toHaveLength(1);
  act(() => panel.setState({ dev: { ...OFF, on: true, logic: logic(10) } }));
  expect(toasts()).toHaveLength(0);
});
