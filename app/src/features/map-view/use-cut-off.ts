import type { DevRoom } from "@/bindings";
import { useRooms } from "@/features/map-view/rooms-data";
import { useOpenDrafts } from "@/features/map-view/use-open-drafts";
import { isCutOff } from "@/features/map-view/zone-exits";

/** The zones drawn on `map` with an exit that no link and no draft leads
 * to. */
export function useCutOff(map: string): DevRoom[] {
  const { links: drafts } = useOpenDrafts(map);
  const rooms = useRooms(map);

  if (rooms.status !== "ok") return [];

  const { links } = rooms.data;

  return rooms.data.rooms.filter(
    (z) => z.label && z.exits.length > 0 && isCutOff(z, map, links, drafts),
  );
}
