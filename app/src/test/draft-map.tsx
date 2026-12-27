import { OutlineRing } from "@/features/map-view/outline-ring";
import { useEditKeys } from "@/features/map-view/use-edit-keys";
import { useShell } from "@/stores/shell";
import { OnMap } from "@/test/on-map";

/** The outline being drawn on a map, once one is, with the undo keys. */
export function DraftMap() {
  const on = useShell((s) => s.pages?.outline !== undefined);

  useEditKeys(true);

  return (
    <OnMap>{on && <OutlineRing frame={[0, 0, 100, 100]} r={0.1} />}</OnMap>
  );
}
