import type { StoreApi } from "zustand";
import { commands, type DevRoom } from "@/bindings";
import { inTurn, offerUndo, settled } from "@/features/map-view/logic-edits";
import type { PanelState } from "@/features/map-view/panel-store";
import { nameOf } from "@/features/map-view/part-title";
import { roomsOf } from "@/features/map-view/rooms-data";
import { otherMap, shownArea } from "@/features/map-view/shown-area";
import { call } from "@/lib/api";
import { toast } from "@/lib/toast";

/** The other age's rooms of the area panel `s` shows, with its age: none
 * where one map does for both, or the logic has no rooms for it. */
export async function otherRooms(s: PanelState) {
  const area = shownArea(s);
  const other = area && otherMap(s, area);
  if (!other) return null;
  const rooms = await roomsOf(s, other.map).then(
    (r) => r.rooms,
    () => [],
  );
  return { age: other.age, rooms };
}

/** Makes `zone` one of both ages, or with `both` off each age's its own,
 * with an Undo. A zone of its name on the other age's map takes its shape,
 * which the message says. */
export async function shareZone(
  panel: StoreApi<PanelState>,
  zone: DevRoom,
  both: boolean,
) {
  try {
    const other = await otherRooms(panel.getState());
    const { version } = await inTurn(() =>
      call(commands.devShareZone(zone.leaf, zone.part, both)),
    );
    const name = nameOf(zone);
    const took =
      zone.part_name &&
      other?.rooms.some((r) => r.part_name === zone.part_name);
    const shared = took
      ? `. The ${other?.age} map's own ${name} took its shape`
      : "";
    offerUndo(
      panel,
      both
        ? `${name} is on both ages' maps${shared}`
        : `${name} is each age's own now`,
      version,
    );
    await settled(panel, version);
  } catch (e) {
    toast.error(e);
  }
}
