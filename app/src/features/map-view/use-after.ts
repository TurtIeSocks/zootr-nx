import type { MapState } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import { areaOf, type Level } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

/** Where it's kept which way the areas the Water Temple changes were picked
 * by hand: by seed, so a new seed follows the game. */
const afterKey = (state: MapState) => `${state.id ?? "none"}`;

/** Whether `level` shows an area the Water Temple's end changes: the adult's
 * Lake Hylia, and the Zoras' three. */
export function thaws(state: MapState, level: Level) {
  const area = areaOf(state, level)?.name ?? "";
  return level.age === 1 && state.thaws[area] !== undefined;
}

/** Shows them after the Water Temple, before it, or as the running game has
 * them. */
export const pickAfter = (state: MapState, after: boolean | undefined) =>
  useShell.setPath(`pages.mapAfter.${afterKey(state)}`, after);

/** Whether `level` shows its area as it is after the Water Temple: as picked,
 * else as in the running game, else before. */
export function useAfter(state: MapState, level: Level) {
  const picked = useShell((s) => s.pages?.mapAfter?.[afterKey(state)]);

  const told = usePanel((s) => s.after);

  return thaws(state, level) && (picked ?? told ?? false);
}

/** Whether those areas follow the running game: undefined with no game, false
 * once picked by hand. */
export function useAfterFollows(state: MapState) {
  const picked = useShell((s) => s.pages?.mapAfter?.[afterKey(state)]);

  const told = usePanel((s) => s.after);

  return told === undefined ? undefined : picked === undefined;
}
