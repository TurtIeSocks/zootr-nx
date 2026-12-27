import {
  partLabel,
  useLevelMap,
  useRooms,
} from "@/features/map-view/rooms-data";
import { useSelectedChecks } from "@/features/map-view/selection-card/use-selected-checks";

/** A part the selected checks can move to. */
export interface Movable {
  key: string;
  label: string;
}

/** The parts the selected checks can move to: their leaf's, when they're
 * all in one, since a part's key means something only in its own. */
export function useMovableParts(): Movable[] {
  const map = useLevelMap();
  const rooms = useRooms(map);
  const checks = useSelectedChecks();

  const leaves = new Set(checks.map((c) => c.leaf));

  if (rooms.status !== "ok" || leaves.size !== 1) return [];

  const all = rooms.data.rooms;

  return all
    .filter((r) => leaves.has(r.leaf))
    .map((r) => ({ key: r.part, label: partLabel(all, r.room, r.part) }));
}
