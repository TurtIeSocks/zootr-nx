import type { DevRoom } from "@/bindings";
import { CheckboxField } from "@/components/toggle-field";
import { usePanelStore } from "@/features/map-view/panel-store";
import { shareZone } from "@/features/map-view/zone-ages";
import { useUi } from "@/stores/ui";

/** Whether the zone is of both ages: one shape, name and delete for the
 * two maps. New zones take it as it was last set. Nothing where one map
 * does for both. */
export function ZoneAges({ room }: { room: DevRoom }) {
  const panel = usePanelStore();

  if (room.both_ages === null) return null;

  return (
    <CheckboxField
      className="gap-1.5 text-xs"
      label="Both ages"
      checked={room.both_ages}
      onChange={(both) => {
        useUi.setPath("mapBothAges", both);
        void shareZone(panel, room, both);
      }}
    />
  );
}
