import { createContext, use, useMemo } from "react";
import type { Level } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

/** The levels the 3D map around the caller shows at once: a dungeon's floors,
 * the lowest first. The 2D map has none. */
export const ShownLevels = createContext<Level[] | null>(null);

/** The levels the map around the caller shows at once: `level` alone on the
 * 2D map. */
export function useLevels(level: Level) {
  const levels = use(ShownLevels);

  // Kept: what draws them compares it.
  return useMemo(() => levels ?? [level], [levels, level]);
}

/** The floors the map around the caller shows at once: `floor` alone on the
 * 2D map. */
export function useFloors(floor: string | null) {
  const levels = use(ShownLevels);

  return useMemo(() => levels?.map((l) => l.floor) ?? [floor], [levels, floor]);
}

/** Whether the 3D map around the caller shows floor `away` beside `floor`. */
export const useBeside = (floor: string | null, away: string | null) =>
  useFloors(floor).includes(away) && away !== floor;

/** Whether the 3D map shows a dungeon's every floor, whichever is picked. */
export const useAllFloors = () => useShell((s) => s.pages?.allFloors) ?? false;
