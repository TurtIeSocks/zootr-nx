import { type PanelState, usePanel } from "@/features/map-view/panel-store";
import { areaOf } from "@/lib/map/levels";
import { useUi } from "@/stores/ui";

/** Whether panel `s` can show its area in 3D: debug's alone, and an area
 * with a picture, for its ground is cut to it. */
const can = (s: PanelState) =>
  s.dev.on && !s.bare && !!areaOf(s.state, s.level)?.frame;

/** Whether the map around the caller can be shown in 3D. */
export const useCanThree = () => usePanel(can);

/** Whether the map around the caller is shown in 3D. */
export function useThree() {
  const on = useUi((s) => s.mapThree);

  return usePanel(can) && on;
}
