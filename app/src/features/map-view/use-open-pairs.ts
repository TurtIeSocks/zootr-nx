import { stillOpen } from "@/features/map-view/link-drafts";
import { useRooms } from "@/features/map-view/rooms-data";
import type { LinkPair } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** The drafts on `map` still worth saving. */
export function useOpenPairs(map: string): LinkPair[] {
  const pairs = useShell((s) => s.pages?.linkDrafts?.pairs);

  const rooms = useRooms(map);

  return pairs && rooms.status === "ok" ? stillOpen(pairs, rooms.data) : [];
}
