import { cleanup, fireEvent, render } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Pin } from "@/bindings";
import { TooltipProvider } from "@/components/ui/tooltip";
import { OFF } from "@/features/map-view/dev-view";
import { field, pin, state } from "@/features/map-view/fixture";
import { Steering } from "@/features/map-view/ground/steering";
import { MapSvg } from "@/features/map-view/map-svg";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { row } from "@/routes/checks/fixture";
import { fakeStage } from "@/test/fake-stage";
import { flatMap, found } from "@/test/map-points";

vi.mock("@/bindings", async () => (await import("@/test/dev-game")).bindings);

const level = { area: "FakeField", age: 0 as const, floor: null };

/** A check's pin `y` m up. */
const at = (hash: string, x: number, y: number, z: number): Pin => ({
  ...pin(hash, "FakeField_Child", x, z),
  at: [x, y, z],
});

/** Two checks together, one off from them, and on the 3D map one cut away
 * and one behind ground. */
const PINS = [
  { ...at("1", 10, 5, 10), also: ["2"] },
  at("3", 60, 5, 60),
  at("4", 15, 101, 15),
  at("5", 20, -1, 20),
];

const shown = {
  state: state({ areas: [field()], pins: PINS }),
  rows: ["1", "2", "3", "4", "5"].map((h) => row(h, "Fake Field", `Pot ${h}`)),
  level,
  zoomBy: { current: null },
};

beforeEach(flatMap);
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

/** Draws `map`, and what a panel in dev mode, or not, has of it. */
function show(map: ReactNode, on = true) {
  const panel = createPanel({ state: shown.state, level, dev: { ...OFF, on } });
  render(
    <PanelContext value={panel}>
      <TooltipProvider>{map}</TooltipProvider>
    </PanelContext>,
  );
  return () => [...panel.getState().selected].sort();
}

const flat = (on?: boolean) => {
  const selected = show(
    <MapSvg
      {...shown}
      all={shown.rows}
      doors={[]}
      stones={[]}
      area={field()}
      frame={[0, 0, 100, 72]}
      pictures={[]}
      onMissing={() => {}}
      onLevel={() => {}}
      picked={null}
      onPick={() => {}}
    />,
    on,
  );
  return { el: found('[aria-label="Map of Fake Field"]'), selected };
};

const three = (on?: boolean) => {
  const { stage } = fakeStage();
  stage.el.setPointerCapture = () => {};
  const turn = vi.fn();
  Object.assign(stage, {
    sight: () => ({ at: [0, 0, 0], far: 9, yaw: 0, tilt: 1 }),
    aspect: () => 1,
    turn,
  });
  const selected = show(<Steering {...shown} stage={stage} />, on);
  return { el: stage.el, selected };
};

/** Presses on `el` at 5,5 and drags to 30,30. */
function draw(el: Element, more: { shiftKey?: boolean } = { shiftKey: true }) {
  const to = (x: number) => ({ clientX: x, clientY: x, buttons: 1, ...more });
  fireEvent.pointerDown(el, to(5));
  fireEvent.pointerMove(el, to(30));
  const box = document.querySelector("[data-marquee]");
  fireEvent.pointerUp(el, to(30));
  return box;
}

test.each([
  ["flat", flat, ["1", "2", "4", "5"]],
  ["3D", three, ["1", "2"]],
])(
  "a shift-drag on the %s map selects every check of the pins in its box, those in plain view",
  (_, open, there) => {
    const { el, selected } = open();
    expect(draw(el)?.getAttribute("width")).toBe("25");
    expect(selected()).toEqual(there);
    expect(document.querySelector("[data-marquee]")).toBeNull();
  },
);

test.each([
  ["flat", flat],
  ["3D", three],
])(
  "a plain drag on the %s map, or one with debug off, selects nothing",
  (_, open) => {
    const { el, selected } = open();
    expect(draw(el, {})).toBeNull();
    expect(selected()).toEqual([]);
    cleanup();
    const off = open(false);
    expect(draw(off.el)).toBeNull();
    expect(off.selected()).toEqual([]);
  },
);
