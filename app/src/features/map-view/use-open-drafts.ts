import type { DevDrafts } from "@/bindings";
import { stillOpen } from "@/features/map-view/link-drafts";
import { useRooms } from "@/features/map-view/rooms-data";
import { useShell } from "@/stores/shell";

/** None at all. */
const NONE: DevDrafts = { links: [], checks: [] };

/** The drafts `map` doesn't have by now, those the rest cover too. */
export function useOpenDrafts(map: string): DevDrafts {
  const found = useShell((s) => s.pages?.linkDrafts?.found);

  const rooms = useRooms(map);

  return found && rooms.status === "ok" ? stillOpen(found, rooms.data) : NONE;
}
