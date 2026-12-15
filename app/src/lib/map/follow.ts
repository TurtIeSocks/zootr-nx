import type { Here, MapState } from "@/bindings";
import {
  areaOf,
  type Box,
  firstFloor,
  inside,
  isDungeon,
  isRoom,
  type Level,
  sameLevel,
  WORLD_SIZE,
  xz,
} from "@/lib/map/levels";

/** Link's age as a level's: 0 a child, 1 an adult. */
export const ageOf = (here: Here): 0 | 1 => (here.child ? 0 : 1);

/** Where Link is, as a level: the room plan whose floor he stands on, else
 * his map's area (the one he stands in where areas share a map, else by
 * his spot in their pictures), its age (his own where both ages share the
 * map, as a dungeon's do), and his floor. Null when no area shows his
 * map. */
export function levelOf(state: MapState, here: Here): Level | null {
  const found = state.areas
    .filter((a) => (here.room ? a.name === here.room : !isRoom(a)))
    .flatMap((a) =>
      ([0, 1] as const)
        .filter((age) => a.maps[age] === here.map)
        .map((age) => ({ a, age })),
    )
    .sort(
      (p, q) => Number(q.age === ageOf(here)) - Number(p.age === ageOf(here)),
    );
  const at = xz(here);
  const pick =
    found.find(({ a }) => a.name === here.area) ??
    found.find(({ a }) => a.frame && inside(a.frame as Box, ...at)) ??
    found[0];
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

/** Follow's three states, as a locate control has: off (no mark),
 * following (the map goes with Link), and on but left where it was (the
 * mark moves, the map doesn't). */
export type Mode = "off" | "following" | "on";

/** Follow: its mode and the level shown. */
export interface Follow {
  mode: Mode;
  level: Level;
}

export type FollowAction =
  /** A level picked by hand. */
  | { type: "pick"; level: Level }
  /** The map dragged or zoomed by hand. */
  | { type: "moved" }
  /** The button, with Link's last seen level to go to, if known. */
  | { type: "button"; level: Level | null }
  /** Back to following Link, at his level if known. */
  | { type: "back"; level: Level | null }
  /** Where Link is now. */
  | { type: "seen"; level: Level | null };

export function follow(state: Follow, action: FollowAction): Follow {
  const held = state.mode === "following" ? "on" : state.mode;
  switch (action.type) {
    case "pick":
      return { mode: held, level: action.level };
    case "moved":
      return held === state.mode ? state : { ...state, mode: held };
    case "button":
      return state.mode === "following"
        ? { ...state, mode: "off" }
        : follow(state, { ...action, type: "back" });
    case "back":
      return { mode: "following", level: action.level ?? state.level };
    case "seen":
      // The same level again changes nothing, so nothing saves.
      return state.mode === "following" &&
        action.level &&
        !sameLevel(state.level, action.level)
        ? { ...state, level: action.level }
        : state;
  }
}
