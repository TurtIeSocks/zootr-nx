import type { GameLink } from "@/bindings";

/** One label on a floor, where its links cross. */
export interface LinkMark {
  at: [number, number];
  text: string;
  /** The way it's coloured by: its first in {@link ORDER}. */
  via: string;
}

/** How far apart, in m, two links' crossings may lie and share a label. */
const NEAR = 3;

/** Which way colours a label holding several, rarest first. */
const ORDER = ["door", "crawl", "climb", "jump", "swim", "drop", "walk"];

interface Group {
  key: string;
  at: [number, number][];
  /** Each `from>to` it holds. */
  ways: Set<string>;
  vias: Set<string>;
  head: string;
}

const close = (a: [number, number], b: [number, number]) =>
  Math.hypot(a[0] - b[0], a[1] - b[1]) <= NEAR;

const xy = (p: [number | null, number | null]): [number, number] => [
  p[0] ?? 0,
  p[1] ?? 0,
];

/** The labels for `floor`: one where each pair of rooms on it meets, both
 * ways in one; one at each way off the floor, with the room it reaches
 * (a pit's "↓ 9"); and one where each way from another floor lands. */
export function linkMarks(links: GameLink[], floor: string): LinkMark[] {
  const groups: Group[] = [];
  const add = (
    key: string,
    at: [number, number],
    l: GameLink,
    head: string,
  ) => {
    let g = groups.find((g) => g.key === key && close(g.at[0] ?? at, at));
    if (!g) {
      g = { key, at: [], ways: new Set(), vias: new Set(), head };
      groups.push(g);
    }
    g.at.push(at);
    g.ways.add(`${l.from}>${l.to}`);
    g.vias.add(l.via);
  };
  for (const l of links) {
    const arrow = l.up ? "↑" : "↓";
    if (l.floor === floor && l.lands === floor) {
      const [a, b] = [Math.min(l.from, l.to), Math.max(l.from, l.to)];
      add(`${a}-${b}`, xy(l.at), l, "");
    } else if (l.floor === floor) {
      add(`off-${l.to}`, xy(l.at), l, `${arrow} ${l.to}`);
    } else if (l.lands === floor) {
      add(`on-${l.from}`, xy(l.land), l, `${arrow} from ${l.from}`);
    }
  }
  return groups.map((g) => {
    const [way] = [...g.ways];
    const [from, to] = (way ?? ">").split(">");
    const pair = g.ways.size > 1 ? `${from}⇄${to}` : `${from}→${to}`;
    const vias = ORDER.filter((v) => g.vias.has(v));
    const n = g.at.length;
    return {
      at: [
        g.at.reduce((s, p) => s + p[0], 0) / n,
        g.at.reduce((s, p) => s + p[1], 0) / n,
      ],
      text: `${g.head || pair} ${vias.join("/")}`,
      via: vias[0] ?? "walk",
    };
  });
}
