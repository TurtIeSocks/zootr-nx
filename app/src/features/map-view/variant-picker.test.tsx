import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import type { MapState, Variant } from "@/bindings";
import { floor, state } from "@/features/map-view/fixture";
import { FloorImages } from "@/features/map-view/floor-images";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { VariantPicker } from "@/features/map-view/variant-picker";
import type { Level } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

afterEach(() => {
  cleanup();
  useShell.setPath("pages.mapVariants", undefined);
});

const way = (water: number | null, chosen: number | null): Variant => {
  const at = [water && `Lv${water}`, chosen !== null && `State0${chosen}`];
  const main = ["FakeKeep_1F", ...at.filter(Boolean), "Main"].join("_");
  return { water, state: chosen, layers: ["FakeKeep_1F_Back", main] };
};

/** The keep with a 1F drawn at three water levels in two states each, a
 * 2F by water level alone, and a B1 drawn one way. */
const stated = (id = 7): MapState =>
  state({
    id,
    floors: {
      FakeKeep: [
        floor("B1", ["FakeKeep_B1_Main"]),
        {
          ...floor("1F", []),
          variants: [1, 2, 3].flatMap((w) => [way(w, 0), way(w, 1)]),
        },
        {
          ...floor("2F", []),
          variants: [1, 2, 3].map((w) => ({
            water: w,
            state: null,
            layers: [`FakeKeep_2F_Lv${w}_Main`],
          })),
        },
      ],
    },
  });

const at = (floor: string): Level => ({ area: "FakeKeep", age: 0, floor });

/** The picker beside the floor's pictures, its first way's handed in. */
const both = (map: MapState, level: Level) => (
  <>
    <VariantPicker state={map} level={level} />
    <svg role="img" aria-label="map">
      <FloorImages
        state={map}
        level={level}
        frame={[0, 0, 50, 36]}
        pictures={["first"]}
        onMissing={() => {}}
      />
    </svg>
  </>
);

const drawn = () =>
  [...document.querySelectorAll("image")].map((i) =>
    (i.getAttribute("href") ?? "").replace(/.*\//, "").replace(".png", ""),
  );

test("a floor's pickers swap its pictures, the water level holding across floors", () => {
  const { rerender } = render(both(stated(), at("1F")));
  expect(drawn()).toEqual(["FakeKeep_1F_Back", "FakeKeep_1F_Lv1_State00_Main"]);
  const levels = screen.getByRole("group", { name: "Water level" });
  expect(levels.textContent).toBe("L3L2L1");

  fireEvent.click(screen.getByRole("button", { name: "S1" }));
  fireEvent.click(screen.getByRole("button", { name: "L2" }));
  expect(drawn()).toEqual(["FakeKeep_1F_Back", "FakeKeep_1F_Lv2_State01_Main"]);

  rerender(both(stated(), at("2F")));
  expect(drawn()).toEqual(["FakeKeep_2F_Lv2_Main"]);
  expect(screen.queryByRole("group", { name: "State" })).toBeNull();

  rerender(both(stated(), at("B1")));
  expect(screen.queryByRole("group")).toBeNull();
  expect(drawn()).toEqual(["FakeKeep_B1_Main"]);
});

test("a new seed draws each floor its first way again", () => {
  const { rerender } = render(both(stated(), at("1F")));
  fireEvent.click(screen.getByRole("button", { name: "L3" }));
  rerender(both(stated(8), at("1F")));
  expect(drawn()).toEqual(["FakeKeep_1F_Back", "FakeKeep_1F_Lv1_State00_Main"]);
});

test("the game's way draws until a hand pick, and the mark follows again", () => {
  const panel = createPanel({
    following: { FakeKeep: { "1F": { water: 3, state: 1 } } },
  });
  render(<PanelContext value={panel}>{both(stated(), at("1F"))}</PanelContext>);
  expect(drawn()).toEqual(["FakeKeep_1F_Back", "FakeKeep_1F_Lv3_State01_Main"]);
  const mark = screen.getByRole("button", { name: "Follow the game" });
  expect(mark.getAttribute("aria-pressed")).toBe("true");

  // A hand pick wins, keeping the game's level, and holds as the game moves.
  fireEvent.click(screen.getByRole("button", { name: "S0" }));
  expect(drawn()).toEqual(["FakeKeep_1F_Back", "FakeKeep_1F_Lv3_State00_Main"]);
  expect(mark.getAttribute("aria-pressed")).toBe("false");
  act(() =>
    panel.setState({
      following: { FakeKeep: { "1F": { water: 2, state: 1 } } },
    }),
  );
  expect(drawn()).toEqual(["FakeKeep_1F_Back", "FakeKeep_1F_Lv3_State00_Main"]);

  fireEvent.click(mark);
  expect(drawn()).toEqual(["FakeKeep_1F_Back", "FakeKeep_1F_Lv2_State01_Main"]);
});

test("without a game there is no mark", () => {
  render(both(stated(), at("1F")));
  expect(screen.queryByRole("button", { name: "Follow the game" })).toBeNull();
});
