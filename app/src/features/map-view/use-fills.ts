import { usePanel } from "@/features/map-view/panel-store";
import { useUi } from "@/stores/ui";

/** Whether the map around the caller opens each map filling the view: as
 * its button says, and always on the minimap, which has no button. */
export function useFills() {
  const on = useUi((s) => s.mapFill);

  return usePanel((s) => s.bare) || on;
}
