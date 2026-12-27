import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { OFF } from "@/features/map-view/dev-view";
import { field, state } from "@/features/map-view/fixture";
import { MapTools } from "@/features/map-view/map-tools";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { ThreeButton } from "@/features/map-view/three-button";
import { type Level, WORLD } from "@/lib/map/levels";
import { RequestProvider } from "@/lib/request-provider";
import { useUi } from "@/stores/ui";

vi.mock("@/bindings", async () => (await import("@/test/dev-game")).bindings);
vi.mock(
  "@tauri-apps/api/window",
  async () => (await import("@/test/dev-game")).fakeWindow,
);

afterEach(() => {
  cleanup();
  useUi.setState(useUi.getInitialState());
});

const FIELD: Level = { area: "FakeField", age: 0, floor: null };

/** The 3D button and the editing tools on the map at `level`. */
const show = (level = FIELD, on = true, frame = field().frame) =>
  render(
    <TooltipProvider>
      <PanelContext
        value={createPanel({
          state: state({ areas: [field({ frame })] }),
          level,
          dev: { ...OFF, on },
        })}
      >
        <RequestProvider>
          <ThreeButton />
          <MapTools />
        </RequestProvider>
      </PanelContext>
    </TooltipProvider>,
  );

const three = () => screen.queryByRole("button", { name: "3D" });
const names = () =>
  screen.getAllByRole("button").map((b) => b.getAttribute("aria-label"));

test("only an area with a picture shows in 3D, and only while debug is on", () => {
  show(FIELD, false);
  expect(three()).toBeNull();
  cleanup();
  show(WORLD);
  expect(three()).toBeNull();
  cleanup();
  show(FIELD, true, null);
  expect(three()).toBeNull();
  cleanup();
  show();
  expect(three()).not.toBeNull();
});

test("3D puts away the ruler, which measures the flat map, and flat brings it back", () => {
  show();
  const flat = names();
  fireEvent.click(three() as HTMLElement);
  expect(useUi.getState().mapThree).toBe(true);
  expect(names().length).toBe(flat.length - 1);
  fireEvent.click(three() as HTMLElement);
  expect(names()).toEqual(flat);
});
