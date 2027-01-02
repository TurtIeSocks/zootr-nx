import type {
  Area,
  HintPin,
  HintSource,
  Link,
  MapState,
  Pin,
  Row,
} from "@/bindings";

/** What the map shows: the world (no area), an area at one age, or a
 * dungeon's floor. */
export interface Level {
  area: string | null;
  /** 0 child, 1 adult. A dungeon's maps are the same for both. */
  age: 0 | 1;
  floor: string | null;
}

export const WORLD: Level = { area: null, age: 0, floor: null };

/** The world map picture's size, which its spots are fractions of. */
export const WORLD_SIZE = [4608, 3360] as const;

/** A dungeon has floors, each its own picture, and shows the same map for
 * both ages. One picture for both ages alone doesn't make one. A room
 * plan has floors too. */
export const isDungeon = (a: Area) => a.dungeon;

/** The map a game layer draws for `area` at `level`, and the dungeon
 * floor it keeps to (null on an area's map): a dungeon's one map at its
 * floor, an area its age's map. Null when there's none to draw. */
export function layerMap(
  area: Area,
  level: Level,
): { map: string; floor: string | null } | null {
  const dungeon = isDungeon(area);
  const map = dungeon ? area.maps[0] : area.maps[level.age];

  if (!map || (dungeon && !level.floor)) return null;

  return { map, floor: dungeon ? level.floor : null };
}

/** A room plan: a grotto's or a room's past its host's picture, opened by
 * its badge on its host. */
export const isRoom = (a: Area) => a.host !== null;

/** `[left, top, width, depth]`: a picture's ground, in m, or the world
 * picture's pixels. */
export type Box = [number, number, number, number];

/** Whether ground point `(x, z)` lies in `frame`. */
export const inside = ([left, top, w, d]: Box, x: number, z: number) =>
  x >= left && x <= left + w && z >= top && z <= top + d;

/** `box` with `by` more on every side. */
export const grown = ([x, z, w, d]: Box, by: number): Box => [
  x - by,
  z - by,
  w + 2 * by,
  d + 2 * by,
];

/** `box` stretched to hold the points `spots` too, with `by` round each. */
export function holding(
  [x, z, w, d]: Box,
  spots: (readonly [number, number])[],
  by: number,
): Box {
  const xs = spots.flatMap(([px]) => [px - by, px + by]);
  const zs = spots.flatMap(([, pz]) => [pz - by, pz + by]);
  return between(
    [Math.min(x, ...xs), Math.min(z, ...zs)],
    [Math.max(x + w, ...xs), Math.max(z + d, ...zs)],
  );
}

/** How wide the frame `whole` would be shrunk to just hold `box`: a mark's
 * size goes by it, so a tall box's marks don't shrink with its width. */
export const spanOf = ([, , w, d]: Box, whole: Box) =>
  Math.max(w, (d * whole[2]) / whole[3]);

/** The box with `a` and `b` for its corners. */
export const between = (
  [ax, ay]: readonly [number, number],
  [bx, by]: readonly [number, number],
): Box => [
  Math.min(ax, bx),
  Math.min(ay, by),
  Math.abs(bx - ax),
  Math.abs(by - ay),
];

export const xz = (p: { at: (number | null)[] }) =>
  [p.at[0] ?? 0, p.at[2] ?? 0] as const;

/** A point of the map in m: x (east), y (up), z (south). */
export type Point = readonly [number, number, number];

/** Where `p` stands. */
export const xyz = (p: { at: (number | null)[] }): Point => [
  p.at[0] ?? 0,
  p.at[1] ?? 0,
  p.at[2] ?? 0,
];

/** The area a level shows, if any. */
export const areaOf = (state: MapState, level: Level) =>
  state.areas.find((a) => a.name === level.area);

/** `level`, or the world at its age when the map has no such area, as a
 * level kept from an older map may not. */
export const known = (state: MapState, level: Level): Level =>
  level.area === null || areaOf(state, level)
    ? level
    : { ...WORLD, age: level.age };

/** Whether `a` and `b` show the same map. */
export const sameLevel = (a: Level, b: Level) =>
  a.area === b.area && a.age === b.age && a.floor === b.floor;

/** The levels the 3D map shows at once for `level`: in a dungeon each floor
 * with `all`, the lowest first, else its own alone. */
export function stacked(state: MapState, level: Level, all: boolean): Level[] {
  const area = areaOf(state, level);
  const floors =
    area && isDungeon(area) ? (state.floors[area.pictures[0]] ?? []) : [];
  if (!all || !floors.some((f) => f.label === level.floor)) return [level];
  return floors.map((f) => ({ ...level, floor: f.label }));
}

/** What the level draws over: its area's frame, or the world picture. */
export function frameOf(state: MapState, level: Level): Box | null {
  if (level.area === null) return [0, 0, WORLD_SIZE[0], WORLD_SIZE[1]];
  return (areaOf(state, level)?.frame as Box | null | undefined) ?? null;
}

/** The pictures a level draws, bottom to top. */
export function picturesOf(state: MapState, level: Level): string[] {
  const area = areaOf(state, level);
  if (!area) return ["MapTexWorldAll_00"];
  if (!isDungeon(area)) return [area.pictures[level.age]];
  const floors = state.floors[area.pictures[0]] ?? [];
  return floors.find((f) => f.label === level.floor)?.layers ?? [];
}

/** Whether `pin` stands in `area`: on a map several areas draw (the field's,
 * holding the lake and the ranch) the game's own volumes name which area a
 * pin stands in, and only that area shows it. Where no area draws the map
 * under that name (the Temple of Time in the Market's), each of the map's
 * areas does. A pin on a map holding one area names none. */
function standsIn(state: MapState, area: Area, age: 0 | 1, pin: Placed) {
  const at = pin.stands_in;
  return (
    !at ||
    at === area.name ||
    !state.areas.some((a) => a.name === at && a.maps[age] === area.maps[age])
  );
}

/** Whether `pin` shows on `area` at `age`: in its map and its room plan
 * (one in a room shows on its room's plan alone), standing in it where areas
 * share the map, and in its frame or on one of its drawn floors. */
function shows(state: MapState, area: Area, age: 0 | 1, pin: Placed) {
  if (area.maps[age] !== pin.map) return false;
  if (pin.room !== (isRoom(area) ? area.name : null)) return false;
  if (!standsIn(state, area, age, pin)) return false;
  if (isDungeon(area))
    return (state.floors[area.pictures[0]] ?? []).some(
      (f) => f.label === pin.floor,
    );
  const frame = area.frame as Box | null;
  return frame !== null && inside(frame, ...xz(pin));
}

/** The checks `p` speaks for: its own, and those stacked on its spot. */
const hashesOf = (p: Pin) => [p.hash, ...(p.also ?? [])];

/** Anything placed on a map: a check's pin or a hint's. */
type Placed = Pick<Pin, "map" | "at" | "floor" | "room" | "stands_in">;

/** The hints told on `level`. */
export function hintsOn(state: MapState, level: Level): HintPin[] {
  const area = areaOf(state, level);
  if (!area) return [];
  return state.hints.filter(
    (p) =>
      shows(state, area, level.age, p) &&
      (!isDungeon(area) || p.floor === level.floor),
  );
}

/** The dogs standing on `level`, found or not. */
export function dogsOn(state: MapState, level: Level): HintPin[] {
  const area = areaOf(state, level);
  if (!area) return [];
  return state.dogs.filter(
    (p) =>
      shows(state, area, level.age, p) &&
      (!isDungeon(area) || p.floor === level.floor),
  );
}

/** The pins `level` draws. */
export function pinsOn(state: MapState, level: Level): Pin[] {
  const area = areaOf(state, level);
  if (!area) return [];
  return state.pins.filter(
    (p) =>
      shows(state, area, level.age, p) &&
      (!isDungeon(area) || p.floor === level.floor),
  );
}

/** The room plans whose badges `area`'s picture shows at `age`. */
export const roomsOf = (state: MapState, area: Area, age: 0 | 1): Area[] =>
  state.areas.filter((a) => a.host === area.name && a.maps[age] !== null);

/** `areas`, each room both ages hold (one host, one name) once: the one
 * holding the most checks, else the one at `age`. */
export function oneEach(state: MapState, areas: Area[], age: 0 | 1): Area[] {
  const held = (a: Area) => state.pins.filter((p) => p.room === a.name).length;
  const key = (a: Area) => `${a.host}\n${a.label}`;
  const best = new Map<string, Area>();
  for (const a of areas.filter(isRoom)) {
    const was = best.get(key(a));
    const better =
      !was ||
      held(a) > held(was) ||
      (held(a) === held(was) && a.maps[age] !== null && was.maps[age] === null);
    if (better) best.set(key(a), a);
  }
  return areas.filter((a) => !isRoom(a) || best.get(key(a)) === a);
}

/** The seed's hints `area` shows at `age` not yet read, on any
 * floor and in any of its room plans, each once: the hints a badge counts
 * with its checks. */
export function unreadAt(
  state: MapState,
  area: Area,
  age: 0 | 1,
  hints: HintSource[],
): HintPin[] {
  const areas = [area, ...roomsOf(state, area, age)];
  const shown = state.hints.filter((p) =>
    areas.some((a) => shows(state, a, age, p)),
  );
  return unread(hints, shown);
}

/** Of `pins`, those of `hints` (the seed's) not yet read, each once: a hint
 * told in two maps has a pin in each. */
export function unread(hints: HintSource[], pins: HintPin[]): HintPin[] {
  const names = new Set(hints.filter((s) => !s.read).map((s) => s.name));
  const seen = new Set<string>();
  return pins.filter(
    (p) => names.has(p.name) && !seen.has(p.name) && !!seen.add(p.name),
  );
}

/** The pins `area` shows at `age`, on any floor and in any of its room
 * plans, each check once: a check placed in two of its maps has a pin in
 * each. */
export function pinsAt(state: MapState, area: Area, age: 0 | 1): Pin[] {
  const seen = new Set<string>();
  const areas = [area, ...roomsOf(state, area, age)];
  return state.pins.filter(
    (p) =>
      areas.some((a) => shows(state, a, age, p)) &&
      !seen.has(p.hash) &&
      !!seen.add(p.hash),
  );
}

/** The rows `level` counts at its age, as its badge on the world does:
 * an area's on every floor, and on the world every badged area's but
 * those `hidden` (not yet found or visited). */
export function rowsOn(
  state: MapState,
  level: Level,
  rows: Row[],
  hidden: Set<string>,
): Row[] {
  const area = areaOf(state, level);
  const areas = area ? [area] : state.areas.filter((a) => a.world);
  const shown = new Set(
    areas
      .filter((a) => !hidden.has(a.name))
      .flatMap((a) => pinsAt(state, a, level.age))
      .flatMap(hashesOf),
  );
  return rows.filter((r) => shown.has(r.spot.hash));
}

/** The rows no level shows a pin for: gifts given in a scene, and checks
 * in maps with no picture. */
export function offMap(state: MapState, rows: Row[]): Row[] {
  const shown = new Set(
    state.pins
      .filter((p) =>
        state.areas.some((a) =>
          ([0, 1] as const).some((age) => shows(state, a, age, p)),
        ),
      )
      .flatMap(hashesOf),
  );
  return rows.filter((r) => !shown.has(r.spot.hash));
}

/** A dungeon's first floor at or above 1F, else its lowest. */
export function firstFloor(state: MapState, area: Area): string | null {
  const floors = state.floors[area.pictures[0]] ?? [];
  return (
    (floors.find((f) => !f.label.startsWith("B")) ?? floors[0])?.label ?? null
  );
}

/** `level` at `age`, where its area has a map for that age. */
export function atAge(state: MapState, level: Level, age: 0 | 1): Level {
  const area = areaOf(state, level);
  return !area || (isDungeon(area) && !isRoom(area)) || area.maps[age] !== null
    ? { ...level, age }
    : level;
}

/** The floor of dungeon `area` its way out to `from` stands on: where Link
 * comes in from there. */
function arrivalFloor(state: MapState, area: Area, from: Area): string | null {
  const link = state.links.find(
    (l) =>
      l.map === area.maps[0] && l.floor !== null && from.maps.includes(l.to),
  );
  return link?.floor ?? null;
}

/** The level that opens `area`, keeping `age` where it has a map. Entered
 * from another area, a dungeon opens on the floor Link comes in on. */
export function levelFor(
  state: MapState,
  area: Area,
  age: 0 | 1,
  from?: Area,
): Level {
  const shown =
    isDungeon(area) && !isRoom(area)
      ? age
      : area.maps[age] !== null
        ? age
        : age === 0
          ? 1
          : 0;
  if (isDungeon(area)) {
    const floor =
      (from && arrivalFloor(state, area, from)) ?? firstFloor(state, area);
    return { area: area.name, age: shown, floor };
  }
  return { area: area.name, age: shown, floor: null };
}

/** How many of `n` `thing`s: "1 check", "2 hints". */
const many = (n: number, thing: string) => `${n} ${thing}${n === 1 ? "" : "s"}`;

/** A badge's label with what it counts: "Kokiri Forest: 3 checks, 1 hint". */
export const counted = (label: string, checks: number, hints: number) =>
  `${label}: ${many(checks, "check")}, ${many(hints, "hint")}`;

/** Whether `age` (0 child, 1 adult) can get `row`'s check: true unless
 * only the other age can. */
export const forAge = (age: 0 | 1) => (row: Row) =>
  row.age === null || row.age === (age === 0 ? "Child" : "Adult");

/** A way out of the level's area into another overworld area. */
export interface Exit {
  link: Link;
  to: Area;
}

/** The ways out a level draws into an overworld area at its age: an
 * overworld area's within its picture, a dungeon's on the floor shown. A
 * way into a dungeon is its door's badge. */
export function exitsOn(state: MapState, level: Level): Exit[] {
  const area = areaOf(state, level);
  const frame = area?.frame as Box | null | undefined;
  if (!area || !frame) return [];
  const dungeon = isDungeon(area);
  const map = area.maps[level.age];
  return state.links.flatMap((link) => {
    const to = state.areas.find(
      (a) =>
        a !== area &&
        !isDungeon(a) &&
        a.maps[level.age] === link.to &&
        (link.to_area === null || a.name === link.to_area),
    );
    const here = dungeon
      ? link.floor === level.floor
      : (link.area === null || link.area === area.name) &&
        inside(frame, ...xz(link));
    return link.map === map && to && here ? [{ link, to }] : [];
  });
}

/** Where `level` stands its marks, on its picture: its pins, its doors and
 * grottos, and its ways out. None on the world map. */
export function spotsOn(state: MapState, level: Level) {
  const area = areaOf(state, level);
  const frame = area?.frame as Box | null | undefined;
  if (!area || !frame) return [];
  const doors = isDungeon(area)
    ? []
    : [
        ...state.doors.filter((d) => d.map === area.maps[level.age]),
        ...roomsOf(state, area, level.age).flatMap(({ door }) =>
          door ? { at: door } : [],
        ),
      ];
  const exits = exitsOn(state, level).map(({ link }) => link);
  return [...pinsOn(state, level), ...doors, ...exits]
    .map(xz)
    .filter(([x, z]) => inside(frame, x, z));
}

/** The level that draws `pin`, at `age` where both ages do: its area's, on
 * its floor in a dungeon. None where no area's picture holds it. */
export function levelOfPin(
  state: MapState,
  pin: Placed,
  age: 0 | 1,
): Level | null {
  for (const at of [age, age === 0 ? 1 : 0] as const) {
    for (const area of state.areas) {
      if (!shows(state, area, at, pin)) continue;
      return {
        area: area.name,
        age: at,
        floor: isDungeon(area) ? pin.floor : null,
      };
    }
  }
  return null;
}
