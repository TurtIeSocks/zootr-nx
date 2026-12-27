import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import type { Mode } from "@/lib/map/follow";
import { WORLD } from "@/lib/map/levels";
import { useUi } from "@/stores/ui";
import { TurnButton } from "./turn-button";

afterEach(() => {
  cleanup();
  useUi.setPath("map.follow", null);
  useUi.setPath("mapTurns", "off");
});

/** The button while Follow is `mode`. */
function open(mode: Mode) {
  useUi.setPath("map.follow", { mode, level: WORLD });
  render(
    <PanelContext value={createPanel()}>
      <TurnButton />
    </PanelContext>,
  );
  return screen.getByRole("button");
}
const now = () => useUi.getState().mapTurns;

test("each click goes on to the next of the three", () => {
  const button = open("following");
  const seen = [0, 1, 2].map(() => {
    fireEvent.click(button);
    return [now(), button.getAttribute("aria-pressed")];
  });
  expect(seen).toEqual([
    ["turn", "true"],
    ["tilt", "true"],
    ["off", "false"],
  ]);
});

test("once the map has let go a click takes the same choice back up, with Follow", () => {
  useUi.setPath("mapTurns", "tilt");
  const button = open("on");
  expect(button.getAttribute("aria-pressed")).toBe("false");
  fireEvent.click(button);
  expect(now()).toBe("tilt");
  expect(useUi.getState().map.follow?.mode).toBe("following");
  expect(button.getAttribute("aria-pressed")).toBe("true");
});

test("with Follow off it does nothing", () => {
  fireEvent.click(open("off"));
  expect(now()).toBe("off");
});
