import type {
  Area,
  BenchNeed,
  BenchOpener,
  MapState,
  OpenedBy,
  Pin,
} from "@/bindings";
import {
  areaOf,
  type Box,
  isDungeon,
  type Level,
  levelOfPin,
  sameLevel,
} from "@/lib/map/levels";
import type { Glow } from "@/lib/spoiler/glow";

/** One check opening another, by hash. */
export interface Arrow {
  from: string;
  to: string;
  glow: Glow;
}

/** The spoiler's own word for how a check needs what opened it. */
const glowOf = (need: BenchNeed): Glow => (need === "All" ? "all" : "any");

/** The check an opener is, if it's one. */
const checkOf = (opener: BenchOpener) =>
  opener === "Start" ? undefined : opener.Check;

/** The event an opener is, if it's one. */
const eventOf = (opener: BenchOpener) =>
  opener === "Start" ? undefined : opener.Event;

/** The arrows `opened` has between checks, from the check whose item
 * opened one to it: the events and the start have no check to draw from.
 * What `focus` opens glows as unlocked, as the Spoiler Log's pick does. */
export const arrowsOf = (opened: OpenedBy[], focus: string | null): Arrow[] =>
  opened.flatMap((o) =>
    o.by.flatMap(([opener, need]): Arrow[] => {
      const from = checkOf(opener);
      if (from === undefined) return [];
      return [
        { from, to: o.check, glow: from === focus ? "unlocked" : glowOf(need) },
      ];
    }),
  );

/** The pin that speaks for check `hash`: its own, or the one it shares a
 * spot with. */
const pinOf = (state: MapState, hash: string): Pin | undefined =>
  pinsByHash(state).get(hash);

/** Each map's pins by the hash of every check they speak for, once made. */
const indexed = new WeakMap<MapState, Map<string, Pin>>();

function pinsByHash(state: MapState): Map<string, Pin> {
  const had = indexed.get(state);
  if (had) return had;
  const by = new Map<string, Pin>();
  for (const p of state.pins) {
    for (const h of [...(p.also ?? []), p.hash]) by.set(h, p);
  }
  indexed.set(state, by);
  return by;
}

/** An arrow with both ends on the level. */
export interface Drawn {
  from: Pin;
  to: Pin;
  glow: Glow;
}

/** An arrow with one end on the level and the other on another: it ends at
 * the frame's edge, where a badge names the other level. */
export interface Edge {
  /** The end on this level. */
  pin: Pin;
  /** The arrow leaves `pin`, and so points at the other level. */
  out: boolean;
  glow: Glow;
  /** The level the other end is on. */
  at: Level;
}

/** What `arrows` draw on `level`: those between its pins, and those that
 * cross to another level. Those to one of `beside`, shown with it, go all
 * the way, and only the level each leaves has it. An arrow nowhere on it
 * isn't drawn. */
export function reachOn(
  state: MapState,
  level: Level,
  arrows: Arrow[],
  beside: Level[] = [],
): { drawn: Drawn[]; edges: Edge[] } {
  const drawn: Drawn[] = [];
  const edges: Edge[] = [];
  for (const { from, to, glow } of arrows) {
    const [a, b] = [pinOf(state, from), pinOf(state, to)];
    if (!a || !b || a === b) continue;
    const [at, on] = [
      levelOfPin(state, a, level.age),
      levelOfPin(state, b, level.age),
    ];
    const [here, there] = [
      !!at && sameLevel(at, level),
      !!on && sameLevel(on, level),
    ];
    const shown = (l: Level | null) =>
      !!l && beside.some((other) => sameLevel(other, l));
    if (here && (there || shown(on))) drawn.push({ from: a, to: b, glow });
    else if (there && shown(at)) continue;
    else if (here && on) edges.push({ pin: a, out: true, glow, at: on });
    else if (there && at) edges.push({ pin: b, out: false, glow, at });
  }
  return { drawn, edges };
}

/** The edges that go on in one level, grouped, in the order they first
 * come: one badge names it for all of them. */
export function groupEdges(edges: Edge[]): { at: Level; edges: Edge[] }[] {
  const groups: { at: Level; edges: Edge[] }[] = [];
  for (const edge of edges) {
    const group = groups.find((g) => sameLevel(g.at, edge.at));
    if (group) group.edges.push(edge);
    else groups.push({ at: edge.at, edges: [edge] });
  }
  return groups;
}

/** Two areas, one's check opening the other's. */
export interface Join {
  from: Area;
  to: Area;
  glow: Glow;
}

/** What `arrows` join on the world map: each area with a badge there to
 * another, once for each way it's needed. */
export function joinAreas(
  state: MapState,
  level: Level,
  arrows: Arrow[],
): Join[] {
  const seen = new Set<string>();
  const joins: Join[] = [];
  const badged = (a: Area | undefined) =>
    a?.world && a.maps[level.age] ? a : null;
  for (const { from, to, glow } of arrows) {
    const [a, b] = [pinOf(state, from), pinOf(state, to)];
    if (!a || !b) continue;
    const [x, y] = [
      levelOfPin(state, a, level.age),
      levelOfPin(state, b, level.age),
    ];
    const [source, target] = [
      x && badged(areaOf(state, x)),
      y && badged(areaOf(state, y)),
    ];
    if (!source || !target || source === target) continue;
    const key = `${source.name}>${target.name}>${glow}`;
    if (seen.has(key)) continue;
    seen.add(key);
    joins.push({ from: source, to: target, glow });
  }
  return joins;
}

/** The point on `frame`'s nearest side to `[x, z]`, `inset` inside it. */
export function edgePoint(
  [left, top, w, d]: Box,
  [x, z]: readonly [number, number],
  inset = 0,
): [number, number] {
  const cx = Math.min(Math.max(x, left), left + w);
  const cz = Math.min(Math.max(z, top), top + d);
  const sides: { gap: number; at: [number, number] }[] = [
    { gap: cx - left, at: [left + inset, cz] },
    { gap: left + w - cx, at: [left + w - inset, cz] },
    { gap: cz - top, at: [cx, top + inset] },
    { gap: top + d - cz, at: [cx, top + d - inset] },
  ];
  return sides.reduce((a, b) => (b.gap < a.gap ? b : a)).at;
}

/** What a level is called on a badge: its area, with its floor in a
 * dungeon. */
export function levelLabel(state: MapState, level: Level): string {
  const area = areaOf(state, level);
  if (!area) return "World";
  return area.label + (isDungeon(area) && level.floor ? ` ${level.floor}` : "");
}

/** One line of a check's chain as text. */
export interface Line {
  /** How this check needs the first of the line. */
  glow: Glow;
  text: string;
}

/** `hash`'s chain as text, a line for each check or event that opened it:
 * the first needed opener of each, back to where it ends, then this one.
 * `name` says how a check reads. A check nothing opened but the start
 * says so. */
export function chainText(
  opened: OpenedBy[],
  hash: string,
  name: (hash: string) => string,
): Line[] {
  const by = new Map(opened.map((o) => [o.check, o.by]));
  const first = (check: string) =>
    [...(by.get(check) ?? [])].sort(
      ([, a], [, b]) => Number(a === "Any") - Number(b === "Any"),
    )[0]?.[0];
  const path = (check: string, seen: Set<string>): string[] => {
    if (seen.has(check)) return [];
    seen.add(check);
    const opener = first(check);
    return [...before(opener, seen), name(check)];
  };
  const before = (opener: BenchOpener | undefined, seen: Set<string>) => {
    const check = opener && checkOf(opener);
    const event = opener && eventOf(opener);
    if (check !== undefined) return path(check, seen);
    return event === undefined ? [] : [event];
  };
  const lines = (by.get(hash) ?? []).map(([opener, need]): Line => {
    const earlier = before(opener, new Set([hash]));
    return {
      glow: glowOf(need),
      text: earlier.length
        ? [...earlier, "this"].join(" → ")
        : "Open from the start",
    };
  });
  return lines.filter(
    (l, i) =>
      lines.findIndex((o) => o.text === l.text && o.glow === l.glow) === i,
  );
}
