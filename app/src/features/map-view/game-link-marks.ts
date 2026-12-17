import type { GameLink } from "@/bindings";

/** One dot on a floor, where its links cross. */
export interface LinkMark {
  /** Its floor and point, which name it in its hover key. */
  id: string;
  at: [number, number];
  /** Its card's title, then one line a way. */
  title: string;
  lines: string[];
  /** The way it's coloured by: its first in {@link ORDER}. */
  via: string;
  /** Its way's icon. */
  glyph: string;
  /** For a way between floors: its letter, on its dot on each floor. */
  letter?: string;
  /** For a way between floors: the floor it leads to or comes from, and
   * its dot there, which a click opens. */
  other?: { floor: string; id: string };
}

/** How far apart, in m, two links' crossings may lie and share a dot. */
const NEAR = 3;

/** Which way colours a dot holding several, rarest first. */
const ORDER = ["door", "crawl", "climb", "jump", "swim", "drop", "walk"];

/** Each way's icon on its dot. */
const ICON: Record<string, string> = {
  walk: "👣",
  door: "🚪",
  drop: "⬇️",
  fall: "⬇️",
  climb: "🪜",
  crawl: "🐛",
  jump: "🦘",
  swim: "🏊",
  dive: "🤿",
  hookshot: "🪝",
  longshot: "🪝",
};

interface Group {
  key: string;
  floor: string;
  at: [number, number][];
  ways: GameLink[];
  /** Its way between floors' gate: such a group joins by key alone, not
   * by distance as well. */
  gate?: number;
}

const close = (a: [number, number], b: [number, number]) =>
  Math.hypot(a[0] - b[0], a[1] - b[1]) <= NEAR;

const xy = (p: [number | null, number | null]): [number, number] => [
  p[0] ?? 0,
  p[1] ?? 0,
];

const mean = (ps: [number, number][], i: 0 | 1) =>
  ps.reduce((s, p) => s + p[i], 0) / ps.length;

/** Gate `n`'s letter: A to Z, then A2 and on. */
export const letterOf = (n: number) =>
  String.fromCharCode(65 + (n % 26)) +
  (n >= 26 ? `${Math.floor(n / 26) + 1}` : "");

const idOf = (g: Group) =>
  `${g.floor}@${mean(g.at, 0).toFixed(1)},${mean(g.at, 1).toFixed(1)}`;

/** Every floor's groups: one where each pair of rooms on a floor meets,
 * both ways in one, and one on each floor a way between floors (a pit, a
 * ladder) leaves or lands on, by its gate. */
function groupsOf(links: GameLink[]): Group[] {
  const groups: Group[] = [];
  const add = (
    floor: string,
    key: string,
    at: [number, number],
    l: GameLink,
  ) => {
    const gate = l.floor === l.lands ? undefined : (l.gate ?? undefined);
    const had = groups.find(
      (h) =>
        h.floor === floor &&
        h.key === key &&
        (gate !== undefined || close(h.at[0] ?? at, at)),
    );
    const group = had ?? { key, floor, at: [], ways: [], gate };
    if (!had) groups.push(group);
    group.at.push(at);
    group.ways.push(l);
  };
  for (const l of links) {
    if (l.floor === l.lands) {
      const [a, b] = [Math.min(l.from, l.to), Math.max(l.from, l.to)];
      add(l.floor, `${a}-${b}`, xy(l.at), l);
    } else {
      const key = `gate-${l.gate ?? `${l.from}-${l.to}`}`;
      add(l.floor, key, xy(l.at), l);
      add(l.lands, key, xy(l.land), l);
    }
  }
  return groups;
}

/** What a way between floors does on `floor`: where it goes, or where it
 * comes from. */
const between = (w: GameLink, floor: string) =>
  w.floor === floor ? `, to ${w.lands}` : `, from ${w.floor}`;

/** `lines` with each repeat folded into its first, counted: a pair of
 * rooms often meets at several points close together. */
const counted = (lines: string[]) => {
  const seen = new Map<string, number>();
  for (const l of lines) seen.set(l, (seen.get(l) ?? 0) + 1);
  return [...seen].map(([l, n]) => (n > 1 ? `${l} ×${n}` : l));
};

/** The dots for `floor`: one where each pair of rooms on it meets, and
 * one at each way to or from another floor, lettered alike on both. */
export function linkMarks(links: GameLink[], floor: string): LinkMark[] {
  const groups = groupsOf(links);
  return groups
    .filter((g) => g.floor === floor)
    .map((g) => {
      const via = ORDER.find((v) => g.ways.some((w) => w.via === v)) ?? "walk";
      const lines = counted(
        g.ways.map((w) => {
          const tail = w.floor === w.lands ? "" : between(w, floor);
          return `${w.from} to ${w.to} by ${w.via}${tail}`;
        }),
      );
      const base = {
        id: idOf(g),
        at: [mean(g.at, 0), mean(g.at, 1)] as [number, number],
        lines,
        via,
      };
      if (g.gate === undefined && g.ways.every((w) => w.floor === w.lands)) {
        const [a, b] = g.key.split("-");
        return {
          ...base,
          title: `Rooms ${a} and ${b}`,
          glyph: ICON[via] ?? "•",
        };
      }
      const leaves = g.ways.find((w) => w.floor === floor);
      const way = leaves ?? (g.ways[0] as GameLink);
      const to = leaves ? way.lands : way.floor;
      const there = groups.find((h) => h.floor === to && h.key === g.key);
      const letter = g.gate === undefined ? "" : letterOf(g.gate);
      const dir = way.up ? "Up" : "Down";
      const title = `${letter ? `${letter}: ` : ""}${dir} ${leaves ? "to" : "from"} ${to}`;
      // Where Link lands from a pit: he comes down, not goes.
      const landing = !leaves && (via === "drop" || via === "fall");
      return {
        ...base,
        title,
        glyph: landing ? "🪂" : (ICON[via] ?? "•"),
        ...(letter && { letter }),
        ...(there && { other: { floor: to, id: idOf(there) } }),
      };
    });
}
