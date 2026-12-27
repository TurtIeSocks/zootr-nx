import { VectorSquare } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { showZones } from "@/features/map-view/debug-layers";
import { usePanel } from "@/features/map-view/panel-store";
import { closeRuler } from "@/features/map-view/ruler-tool";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

/** Shows every zone's corners on the map to change, and has a drag on a
 * zone move it, or only the corners of the zone whose card is open again.
 * Lit while it's all of them. The Zones layer comes on with it, and the
 * ruler, which takes the map's clicks, goes. */
export function EditZonesButton() {
  const edits = useShell((s) => s.pages?.editZones) ?? false;
  const shown = useUi((s) => s.mapZones);

  const world = usePanel((s) => s.level.area === null);

  const on = edits && shown;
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
        if (!on) showZones();
        useShell.setPath("pages.editZones", !on);
      }}
    >
      <VectorSquare />
    </TipButton>
  );
}
