import type { MapHook } from "@/bindings";
import { loadPickups } from "@/features/map-view/hooks-data";
import { without } from "@/features/map-view/link-drafts";
import { useRooms } from "@/features/map-view/rooms-data";
import { useOpenDrafts } from "@/features/map-view/use-open-drafts";
import { useLoad } from "@/lib/use-load";
import { useShell } from "@/stores/shell";

/** None at all, for a map that fetches none. */
const load = async (map: string): Promise<MapHook[]> =>
  map ? loadPickups(map) : [];

/** The checks Link fetches on `map`, saved or drafted, each with the floor
 * he does it from. Those he walks to are left out. */
export function useFetched(map: string): MapHook[] {
  const covered = useShell((s) => s.pages?.linkDrafts?.covered);

  const drafts = useOpenDrafts(map);
  const rooms = useRooms(map);

  const zones = rooms.status === "ok" ? rooms.data.rooms : [];
  const all = new Set(
    [
      ...zones.flatMap((z) => z.rules.filter((c) => c.fetched)),
      ...without(drafts, covered).checks,
    ].map((c) => c.hash),
  );

  // They take a while the first time, so only once there's one to show.
  const pickups = useLoad(load, all.size > 0 ? map : "", true);

  if (pickups.status !== "ok") return [];

  return pickups.data.filter((p) => p.hash !== null && all.has(p.hash));
}
