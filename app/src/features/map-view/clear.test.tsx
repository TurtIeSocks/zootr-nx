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
import { taken } from "@/features/map-view/clear-map";
import { OFF } from "@/features/map-view/dev-view";
import { state } from "@/features/map-view/fixture";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { roomKey } from "@/features/map-view/rooms-data";
import { type Level, WORLD } from "@/lib/map/levels";
import { RequestProvider } from "@/lib/request-provider";
import { toast, toasts } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";

const answers = vi.hoisted(() => ({
  clears: vi.fn(),
  clear: vi.fn(),
  undo: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: {
    devClears: answers.clears,
    devClearMap: answers.clear,
    devUndoClear: answers.undo,
  },
}));

const TAKES: DevClears = {
  zones: 36,
  drawn: 4,
  links: 19,
  reviewed: 2,
  locks: 3,
  kept: 1,
};

const ok = (data: unknown) => ({ status: "ok", data });
const logic = (version: number) => ({ version }) as DevLogic;

const KEEP: Level = { area: "FakeKeep", age: 0, floor: "1F" };

/** The button on the map at `level`, in dev mode unless `on` says. */
function show(level: Level, on = true) {
  const panel = createPanel({
    state: state(),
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
  answers.undo.mockResolvedValue(ok(null));
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  for (const t of toasts()) toast.dismiss(t.id);
  useChecks.setState({ picked: null });
  useShell.setPath("pages", undefined);
});

test("only dev mode offers it, and not on the world map", () => {
  show(KEEP, false);
  expect(screen.queryByRole("button")).toBeNull();
  cleanup();
  show(WORLD);
  fireEvent.click(button());
  expect(answers.clears).not.toHaveBeenCalled();
});

test("what goes, in words", () => {
  expect(taken(TAKES)).toBe(
    "36 zones, 4 of them drawn, and 19 links, 2 reviewed",
  );
  expect(taken({ ...TAKES, zones: 1, drawn: 0, reviewed: 0 })).toBe(
    "1 zone and 19 links",
  );
});

test("the dialog says what goes, and Cancel clears nothing", async () => {
  show(KEEP);
  fireEvent.click(button());
  const dialog = await screen.findByRole("dialog");
  expect(dialog.textContent).toContain(taken(TAKES));
  expect(dialog.textContent).toContain("(1 zone)");
  expect(dialog.textContent).toContain("3 locked doors inside a single room");
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(answers.clear).not.toHaveBeenCalled();
});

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
  expect(answers.clear).toHaveBeenCalledWith("FakeKeep");
  expect(useChecks.getState().picked).toBeNull();
  const [done] = toasts();
  expect(done?.lasting).toBe(true);
  // The clear's own version leaves the undo, as does one read midway.
  act(() => panel.setState({ dev: { ...OFF, on: true, logic: logic(8) } }));
  act(() => panel.setState({ dev: { ...OFF, on: true, logic: logic(9) } }));
  expect(toasts()).toHaveLength(1);
  done?.action?.run();
  await waitFor(() => expect(answers.undo).toHaveBeenCalled());
});

test("the next edit takes the undo away", async () => {
  const panel = show(KEEP);
  await clear();
  expect(toasts()).toHaveLength(1);
  act(() => panel.setState({ dev: { ...OFF, on: true, logic: logic(10) } }));
  expect(toasts()).toHaveLength(0);
});
