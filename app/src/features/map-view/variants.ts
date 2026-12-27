import type { Drawn, Floor, MapState, Variant } from "@/bindings";
import { areaOf, isDungeon, type Level } from "@/lib/map/levels";
import type { PagesMoments } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** The picture name of the dungeon `level` is in, none out of one. */
export function dungeonOf(state: MapState, level: Level) {
  const area = areaOf(state, level);
  return area && isDungeon(area) ? area.pictures[0] : null;
}

/** The dungeon floor `level` shows, with its dungeon's picture name. */
export function floorOf(
  state: MapState,
  level: Level,
): { dungeon: string; floor: Floor } | null {
  const dungeon = dungeonOf(state, level);
  if (!dungeon) return null;
  const floor = state.floors[dungeon]?.find((f) => f.label === level.floor);
  return floor ? { dungeon, floor } : null;
}

/** Where `dungeon`'s chosen water level is kept: by seed, so a new seed
 * starts from the first. */
export const waterKey = (state: MapState, dungeon: string) =>
  `${state.id ?? "none"}:${dungeon}`;

/** Where a floor's chosen state is kept. */
export const stateKey = (state: MapState, dungeon: string, floor: string) =>
  `${waterKey(state, dungeon)}:${floor}`;

/** The variant at water level `water` and state `chosen`, each the first
 * variant's when none is chosen: else the first at that level, else the
 * first. */
export function pickVariant(
  variants: Variant[],
  water: number | undefined,
  chosen: number | undefined,
): Variant | undefined {
  const first = variants[0];
  if (!first) return undefined;
  const level = water ?? first.water;
  const at = variants.filter((v) => v.water === level);
  const state = chosen ?? at[0]?.state ?? first.state;
  return at.find((v) => v.state === state) ?? at[0] ?? first;
}

/** The way `dungeon`'s `floor` is drawn: the running game's, `told`, while
 * its dungeon follows the game, else as its pickers chose, `kept`. */
export function variantOf(
  state: MapState,
  dungeon: string,
  floor: Floor,
  told: Drawn | undefined,
  kept: PagesMoments["mapVariants"],
): Variant | undefined {
  const at = waterKey(state, dungeon);
  // A followed floor has at least one axis, so the game's answer holds it.
  return told && !kept?.manual?.[at]
    ? pickVariant(
        floor.variants,
        told.water ?? undefined,
        told.state ?? undefined,
      )
    : pickVariant(
        floor.variants,
        kept?.water?.[at],
        kept?.state?.[stateKey(state, dungeon, floor.label)],
      );
}

/** One axis's values among `variants`, in their order. */
export const axisOf = (variants: Variant[], axis: "water" | "state") => [
  ...new Set(variants.flatMap((v) => (v[axis] === null ? [] : [v[axis]]))),
];

/** Picks `dungeon`'s `floor` drawn at `water` and `chosen` by hand, which
 * stops the dungeon following the game until the next seed or its
 * follow mark. */
export function pickByHand(
  state: MapState,
  dungeon: string,
  floor: string,
  water: number | null | undefined,
  chosen: number | null | undefined,
) {
  const at = waterKey(state, dungeon);
  useShell.setPath(`pages.mapVariants.manual.${at}`, true);
  if (water != null) useShell.setPath(`pages.mapVariants.water.${at}`, water);
  if (chosen != null)
    useShell.setPath(
      `pages.mapVariants.state.${stateKey(state, dungeon, floor)}`,
      chosen,
    );
}
