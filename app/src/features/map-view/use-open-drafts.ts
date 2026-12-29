import type { DevLinkDraft } from "@/bindings";
import { stillOpen } from "@/features/map-view/link-drafts";
import { useRooms } from "@/features/map-view/rooms-data";
import { useShell } from "@/stores/shell";

/** The drafts on `map` its links don't have yet, those the rest cover
 * too. */
export function useOpenDrafts(map: string): DevLinkDraft[] {
  const found = useShell((s) => s.pages?.linkDrafts?.found);

  const rooms = useRooms(map);

  return found && rooms.status === "ok" ? stillOpen(found, rooms.data) : [];
}
