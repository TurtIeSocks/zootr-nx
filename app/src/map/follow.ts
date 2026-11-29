import type { Here, MapState } from "@/bindings";
import {
  areaOf,
  type Box,
  firstFloor,
  inside,
  isDungeon,
  type Level,
  WORLD_SIZE,
  xz,
} from "@/map/levels";

/** Where Link is, as a level: his map's area (by his spot where areas share
 * a map), its age, and his floor. Null when no area shows his map. */
export function levelOf(state: MapState, here: Here): Level | null {
  const found = state.areas.flatMap((a) =>
    ([0, 1] as const)
      .filter((age) => a.maps[age] === here.map)
      .map((age) => ({ a, age })),
  );
  const at = xz(here);
  const pick =
    found.find(({ a }) => a.frame && inside(a.frame as Box, ...at)) ?? found[0];
  if (!pick) return null;
  return isDungeon(pick.a)
    ? {
        area: pick.a.name,
        age: pick.age,
        floor: here.floor ?? firstFloor(state, pick.a),
      }
    : { area: pick.a.name, age: pick.age, floor: null };
}

/** Where `level` draws Link: on the world map at his area's spot, else at
 * his own spot while it shows his area (at his age) and floor. */
export function linkOn(
  state: MapState,
  level: Level,
  here: Here,
): [number, number] | null {
  const his = levelOf(state, here);
  const area = his && areaOf(state, his);
  if (!his || !area) return null;
  if (level.area === null) {
    if (!area.world) return null;
    const [u, v] = area.world;
    return [(u ?? 0) * WORLD_SIZE[0], (v ?? 0) * WORLD_SIZE[1]];
  }
  const shown =
    his.area === level.area &&
    his.floor === level.floor &&
    (isDungeon(area) || his.age === level.age);
  return shown ? [...xz(here)] : null;
}

/** Follow: the level shown, and whether it follows Link. Picking a level
 * by hand stops following until Follow is picked again. */
export interface Follow {
  following: boolean;
  level: Level;
}

export type FollowAction =
  | { type: "pick"; level: Level }
  /** Follow again, going straight to Link's last seen level if known. */
  | { type: "follow"; level?: Level | null }
  | { type: "seen"; level: Level | null };

export function follow(state: Follow, action: FollowAction): Follow {
  switch (action.type) {
    case "pick":
      return { following: false, level: action.level };
    case "follow":
      return { following: true, level: action.level ?? state.level };
    case "seen":
      return state.following && action.level
        ? { ...state, level: action.level }
        : state;
  }
}
