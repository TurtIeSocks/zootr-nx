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
  at: [number, number][];
  ways: GameLink[];
  title: string;
  /** What each way's line adds: the floor it reaches or comes from. */
  floor: (l: GameLink) => string;
}

const close = (a: [number, number], b: [number, number]) =>
  Math.hypot(a[0] - b[0], a[1] - b[1]) <= NEAR;

const xy = (p: [number | null, number | null]): [number, number] => [
  p[0] ?? 0,
  p[1] ?? 0,
];

const mean = (ps: [number, number][], i: 0 | 1) =>
  ps.reduce((s, p) => s + p[i], 0) / ps.length;

/** The dots for `floor`: one where each pair of rooms on it meets, both
 * ways in one; one at each way off the floor (a pit), named by the room
 * it reaches; and one where each way from another floor lands. */
export function linkMarks(links: GameLink[], floor: string): LinkMark[] {
  const groups: Group[] = [];
  const add = (
    at: [number, number],
    l: GameLink,
    g: Omit<Group, "at" | "ways">,
  ) => {
    const had = groups.find((h) => h.key === g.key && close(h.at[0] ?? at, at));
    const group = had ?? { ...g, at: [], ways: [] };
    if (!had) groups.push(group);
    group.at.push(at);
    group.ways.push(l);
  };
  for (const l of links) {
    if (l.floor === floor && l.lands === floor) {
      const [a, b] = [Math.min(l.from, l.to), Math.max(l.from, l.to)];
      const title = `Rooms ${a} and ${b}`;
      add(xy(l.at), l, { key: `${a}-${b}`, title, floor: () => "" });
    } else if (l.floor === floor) {
      const title = `${l.up ? "Up" : "Down"} to room ${l.to}`;
      const floor = (w: GameLink) => `, to ${w.lands}`;
      add(xy(l.at), l, { key: `off-${l.to}`, title, floor });
    } else if (l.lands === floor) {
      const title = `${l.up ? "Up" : "Down"} from room ${l.from}`;
      const floor = (w: GameLink) => `, from ${w.floor}`;
      add(xy(l.land), l, { key: `on-${l.from}`, title, floor });
    }
  }
  return groups.map((g) => {
    const at: [number, number] = [mean(g.at, 0), mean(g.at, 1)];
    const via = ORDER.find((v) => g.ways.some((w) => w.via === v)) ?? "walk";
    return {
      id: `${floor}@${at[0].toFixed(1)},${at[1].toFixed(1)}`,
      at,
      title: g.title,
      lines: g.ways.map((w) => `${w.from} to ${w.to} by ${w.via}${g.floor(w)}`),
      via,
      glyph: ICON[via] ?? "•",
    };
  });
}
