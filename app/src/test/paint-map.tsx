import { act, render } from "@testing-library/react";
import type { ReactNode } from "react";
import type { Area, DevLogic, MapShown } from "@/bindings";
import { OFF } from "@/features/map-view/dev-view";
import { mapShown, state } from "@/features/map-view/fixture";
import { PaintLayer } from "@/features/map-view/ground/paint-layer";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { type View3d, View3dContext } from "@/features/map-view/view-3d";
import { fakeStage } from "./fake-stage";

/** What {@link showPaint} draws. */
interface PaintMapProps {
  /** The map's version, new for each test: rooms are read once for each. */
  version: number;
  /** What's drawn beside the map. */
  beside: ReactNode;
  /** Each part is mounted twice, as a debug build does. */
  strict?: boolean;
}

/** The paint's layer on the keep's first floor. Its second is 5 m up, and
 * every click is on (1, 1, 1). Returns what draws it in another state, or on
 * another floor. */
export async function showPaint({
  version,
  beside,
  strict = false,
}: PaintMapProps) {
  const panel = createPanel({
    state: state(),
    level: { area: "FakeKeep", age: 0, floor: "1F" },
    dev: { ...OFF, on: true, logic: { version } as DevLogic },
  });
  const keep = panel.getState().state.areas.find((a) => a.name === "FakeKeep");
  const view = {
    floorAt: (y: number) => (y < 5 ? "1F" : "2F"),
    footing: () => [1, 1, 1],
  } as unknown as View3d;
  const { stage } = fakeStage();
  const layer = (shown: MapShown, floor = "1F") => (
    <PanelContext value={panel}>
      {beside}
      <View3dContext value={view}>
        <svg role="presentation">
          <PaintLayer
            stage={stage}
            area={keep as Area}
            level={{ area: "FakeKeep", age: 0, floor }}
            frame={[0, 0, 100, 100]}
            shown={shown}
          />
        </svg>
      </View3dContext>
    </PanelContext>
  );
  const { rerender } = render(layer(mapShown()), { reactStrictMode: strict });
  // Its rooms are read.
  await act(async () => {});
  return (shown: MapShown, floor?: string) => rerender(layer(shown, floor));
}
