import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Area } from "@/bindings";
import { TooltipProvider } from "@/components/ui/tooltip";
import { field, keep } from "@/features/map-view/fixture";
import { startOutline } from "@/features/map-view/outline-draft";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { RulerButton } from "@/features/map-view/ruler-button";
import { RulerCard } from "@/features/map-view/ruler-card";
import { RulerLayer } from "@/features/map-view/ruler-layer";
import { closeRuler, openRuler } from "@/features/map-view/ruler-tool";
import { type Level, WORLD } from "@/lib/map/levels";
import { useConfig } from "@/stores/config";
import { init, useMeasure } from "@/stores/measure";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";
import { onBothMaps, placed, spot, viewNow } from "@/test/both-maps";
import { measure } from "@/test/dev-game";
import { OnMap } from "@/test/on-map";

vi.mock("@/bindings", async () => (await import("@/test/dev-game")).bindings);
vi.mock(
  "@tauri-apps/api/window",
  async () => (await import("@/test/dev-game")).fakeWindow,
);

beforeEach(async () => {
  useConfig.setPath("config.dev_tools", true);
  useUi.setPath("measureTicks", ["jump", "hook"]);
  await init();
});

afterEach(async () => {
  cleanup();
  act(closeRuler);
  await act(() => measure(null));
  vi.unstubAllGlobals();
  useMeasure.setState({ live: null, age: null, error: undefined });
  useShell.setPath("pages.outline", undefined);
});

const FIELD: Level = { area: "FakeField", age: 0, floor: null };

/** The map of `area` on `level`, with the ruler's button and card. */
const map = (area: Area | undefined = field(), level: Level = FIELD) =>
  render(
    <PanelContext value={createPanel({ synced: true, level })}>
      <TooltipProvider>
        <RulerButton />
        <RulerCard />
        <OnMap>
          <RulerLayer area={area} level={level} frame={[0, 0, 100, 72]} r={1} />
        </OnMap>
      </TooltipProvider>
    </PanelContext>,
  );

/** The one element `selector` finds. */
function find(selector: string) {
  const found = document.querySelector(selector);
  if (!found) throw new Error(`nothing matches ${selector}`);
  return found;
}

/** Clicks the map at `x`, `z`, and lets the backend answer. */
const click = (x: number, z: number, detail = 1) =>
  act(async () => {
    fireEvent.click(find("[data-ruler-surface]"), {
      clientX: x,
      clientY: z,
      detail,
    });
  });

/** Where the line `selector` finds runs: x and z of each of its points. */
const runs = (selector: string) =>
  (
    find(selector)
      .getAttribute("d")
      ?.match(/-?[\d.]+/g) ?? []
  ).map(Number);

/** Where the measurement runs. */
const ends = () => runs("[data-ruler-line]");

/** A place clicked at `x`, `z`, as the backend has it: with the ground's
 * height from the 3D map. */
const taken = (x: number, z: number) => [x, spot(x, z)[2] ?? null, z];

const drawn = (selector: string) => document.querySelectorAll(selector).length;

const now = () => useMeasure.getState().now;

/** The ruler out, and a line of 4 m drawn with it. */
async function four() {
  act(openRuler);
  await click(10, 10);
  await click(14, 10);
}

/** Measured in the game, from `from` to `to` on Fake Keep's floors. */
const played = (from: string, to: string) => ({
  map: "FakeKeep",
  child: true,
  drawn: false,
  from: { map: "FakeKeep", at: [5, 0, 5], floor: from, room: null },
  to: { map: "FakeKeep", at: [9, 4, 5], floor: to, room: null },
});

onBothMaps(() => {
  test("two clicks measure, the line follows the pointer between them, and a third starts over", async () => {
    map();
    act(openRuler);
    await click(10, 10);
    fireEvent.pointerMove(find("[data-ruler-surface]"), {
      clientX: 13,
      clientY: 14,
    });
    expect(ends()).toEqual([10, 10, 13, 14]);
    expect(now()).toBeNull();
    await click(14, 10);
    expect(now()?.to?.at).toEqual(taken(14, 10));
    const card = find('[aria-label="Distance"]').textContent;
    expect(card).toContain("4.00 m");
    // The flat map knows no heights, so it could be further.
    expect(card?.includes("At least 4.00 m")).toBe(viewNow() === null);
    await click(20, 20);
    expect(placed(find('[data-ruler-end="from"]'))).toEqual([20, 20]);
    expect(drawn('[data-ruler-end="to"]')).toBe(0);
  });

  test("a double-click takes its own first click back", async () => {
    map();
    act(openRuler);
    await click(10, 10);
    expect(drawn("[data-ruler-end]")).toBe(1);
    await click(10, 10, 2);
    expect(drawn("[data-ruler-end]")).toBe(0);
  });

  test("a drawn end drags", async () => {
    map();
    await four();
    const end = find('[data-ruler-end="to"]');
    fireEvent.pointerDown(end, { pointerId: 1, clientX: 14, clientY: 10 });
    fireEvent.pointerMove(end, { pointerId: 1, clientX: 18, clientY: 10 });
    expect(ends()).toEqual([10, 10, 18, 10]);
    await act(async () => {
      fireEvent.pointerUp(end, { pointerId: 1 });
    });
    expect(now()?.to?.at).toEqual(taken(18, 10));
  });

  test("one from the game shows with the ruler away, doesn't drag, and stays when the ruler goes", async () => {
    map(keep(), { area: "FakeKeep", age: 0, floor: "1F" });
    await act(() => measure(played("1F", "1F") as never));
    expect(ends()).toEqual([5, 5, 9, 5]);
    act(openRuler);
    const end = find('[data-ruler-end="to"]');
    fireEvent.pointerDown(end, { pointerId: 1, clientX: 9, clientY: 5 });
    fireEvent.pointerMove(end, { pointerId: 1, clientX: 20, clientY: 5 });
    expect(ends()).toEqual([5, 5, 9, 5]);
    act(closeRuler);
    expect(ends()).toEqual([5, 5, 9, 5]);
  });

  test("one between two floors shows on both, each with its own end", async () => {
    await act(() => measure(played("B1", "1F") as never));
    for (const [floor, end] of [
      ["B1", "from"],
      ["1F", "to"],
    ] as const) {
      map(keep(), { area: "FakeKeep", age: 0, floor });
      expect(drawn("[data-ruler-line]")).toBe(1);
      expect(drawn("[data-ruler-end]")).toBe(1);
      expect(drawn(`[data-ruler-end="${end}"]`)).toBe(1);
      cleanup();
    }
    map(keep(), { area: "FakeKeep", age: 0, floor: "2F" });
    expect(drawn("[data-ruler-line]")).toBe(0);
  });

  test("the picked abilities get ticks, and their rows take them off", async () => {
    map();
    await four();
    // Past the line's end, it runs on to the longest: a hook goes from the
    // hand, which counts where the heights are known.
    const hook = viewNow() ? Math.sqrt(10 ** 2 - 1) : 10;
    expect(runs("[data-ruler-beyond]").slice(-2)).toEqual([
      expect.closeTo(10 + hook),
      10,
    ]);
    expect(drawn("[data-ruler-tick]")).toBe(2);
    const row = [...document.querySelectorAll("button[aria-pressed]")].find(
      (b) => b.textContent?.startsWith("Hookshot"),
    );
    if (!row) throw new Error("no Hookshot row");
    fireEvent.click(row);
    expect(drawn('[data-ruler-tick="hook"]')).toBe(0);
    expect(drawn('[data-ruler-tick="jump"]')).toBe(1);
  });
});

test("Escape puts the ruler away with what it drew, but not from a field", async () => {
  map();
  await four();
  const field = document.body.appendChild(document.createElement("input"));
  fireEvent.keyDown(field, { key: "Escape" });
  expect(drawn("[data-ruler-surface]")).toBe(1);
  await act(async () => {
    fireEvent.keyDown(document.body, { key: "Escape" });
  });
  field.remove();
  expect(drawn("[data-ruler-surface]")).toBe(0);
  expect(now()).toBeNull();
});

test("the ruler and the outline tool put each other away", () => {
  const draft = {
    map: "FakeKeep",
    leaf: "dungeons/fake-keep/room-02-fake-hall",
    room: 2,
    zone: "b",
    floor: "1F",
  };
  act(openRuler);
  act(() => startOutline(draft));
  expect(useShell.getState().pages?.ruler).toBeUndefined();
  act(openRuler);
  expect(useShell.getState().pages?.outline).toBeUndefined();
});

test("the world map has no ruler", async () => {
  map(undefined, WORLD);
  expect(find('[aria-label="Ruler"]').getAttribute("aria-disabled")).toBe(
    "true",
  );
});
