import type { Here, MapState } from "@/bindings";
import {
  type Box,
  firstFloor,
  inside,
  isDungeon,
  type Level,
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

/** Follow: the level shown, and whether it follows Link. Picking a level
 * by hand stops following until Follow is picked again. */
export interface Follow {
  following: boolean;
  level: Level;
}

export type FollowAction =
  | { type: "pick"; level: Level }
  | { type: "follow" }
  | { type: "seen"; level: Level | null };

export function follow(state: Follow, action: FollowAction): Follow {
  switch (action.type) {
    case "pick":
      return { following: false, level: action.level };
    case "follow":
      return { ...state, following: true };
    case "seen":
      return state.following && action.level
        ? { ...state, level: action.level }
        : state;
  }
}
