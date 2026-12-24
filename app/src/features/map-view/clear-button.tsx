import { Eraser } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { ClearDialog } from "@/features/map-view/clear-dialog";
import { askClear } from "@/features/map-view/clear-map";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";
import { useBusy, useRun } from "@/lib/request";

/** Clears the map shown of its zones (draw the logic spec, 5), under the
 * pen in dev mode, once its dialog is answered. */
export function ClearButton() {
  const dev = usePanel((s) => s.dev.on);

  if (!dev) return null;

  return (
    <>
      <ClearTrigger />
      <ClearDialog />
    </>
  );
}

/** The button, off on the world map, which has no zones. */
function ClearTrigger() {
  const world = usePanel((s) => s.level.area === null);

  const panel = usePanelStore();
  const busy = useBusy();
  const run = useRun();

  return (
    <TipButton
      label="Clear the zones"
      className="shadow-md"
      disabled={world || busy}
      tip={
        world
          ? "Open an area first: this clears the map shown"
          : "Clear this map's zones"
      }
      onClick={() => run(() => askClear(panel.getState()))}
    >
      <Eraser />
    </TipButton>
  );
}
