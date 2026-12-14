import type { CheckAt } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import {
  checksIn,
  useLevelMap,
  useRooms,
} from "@/features/map-view/rooms-data";

/** The selected checks found in the room files of the map shown, each in
 * its leaf. */
export function useSelectedChecks(): CheckAt[] {
  const selected = usePanel((s) => s.selected);

  const map = useLevelMap();
  const rooms = useRooms(map);

  return rooms.status === "ok" ? checksIn(rooms.data.rooms, selected) : [];
}
