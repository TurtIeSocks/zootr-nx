import { VectorSquare } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { usePanel } from "@/features/map-view/panel-store";
import { closeRuler } from "@/features/map-view/ruler-tool";
import { useShell } from "@/stores/shell";

/** Shows every zone's corners on the map to change, and has a drag on a
 * zone move it, or only the corners of the zone whose card is open again. Lit while it's all of them. The ruler
 * takes the map's clicks, so it goes. */
export function EditZonesButton() {
  const on = useShell((s) => s.pages?.editZones) ?? false;

  const world = usePanel((s) => s.level.area === null);

  const off = world && !on;

  return (
    <TipButton
      label="Edit zones"
      pressed={on}
      variant={on ? "selected" : "secondary"}
      className="shadow-md"
      disabled={off}
      tip={
        off
          ? "Open an area first: a zone is on its floor"
          : on
            ? "Stop editing every zone"
            : "Edit every zone: drag its corners, or its middle to move it"
      }
      onClick={() => {
        closeRuler();
        useShell.setPath("pages.editZones", !on);
      }}
    >
      <VectorSquare />
    </TipButton>
  );
}
