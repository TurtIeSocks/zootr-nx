import type { KeyDoor, Landmark, LinkLine } from "@/bindings";

/** The layers' marks a hover card names: the dev layers', the game
 * rooms' link dots, the floor zones, the objects and the hookshot
 * targets. */
export type MarkKind =
  "landmark" | "door" | "link" | "game-link" | "zone" | "object" | "hook";

/** A mark the hover names, on map `map`. */
export interface Mark {
  kind: MarkKind;
  map: string;
  id: string;
}

/** A dev layer mark's hover key, its `data-pin`. */
export const markKey = ({ kind, map, id }: Mark) => `mark:${kind}:${map}:${id}`;

/** The mark a hover key names, or null for a check's or a stone's. */
export function markOf(key: string): Mark | null {
  const [head, kind, map, ...id] = key.split(":");
  if (head !== "mark" || !kind || !map || id.length === 0) return null;
  return { kind: kind as MarkKind, map, id: id.join(":") };
}

/** A landmark's id for its mark: its placement's hash, or for one with
 * none (a gap) its name and point. */
export const landmarkId = (l: Landmark) =>
  l.id || `${l.name}@${l.at.join(",")}`;

/** A card's text: blocks of lines, each block's first its title. */
export type Said = string[][];

/** A count of keys, or its range where items or an age change it. */
export const counted = (keys: number[]) =>
  keys.length > 1 ? `${keys[0]}–${keys.at(-1)}` : `${keys[0]}`;

/** A landmark's card: what it is and asks, and each link through it. */
export const landmarkSaid = (l: Landmark): Said => [
  [
    `${l.name}: ${l.needs}`,
    ...l.links.map((k) => `${k.from} > ${k.to} by ${k.via}: ${k.needs}`),
    ...(l.links.length === 0 ? ["no link names it"] : []),
  ],
];

/** A small-key door's card: the parts it leads into and the keys each
 * asks. */
export const doorSaid = (door: KeyDoor): Said => [
  [
    "Small-key door",
    ...door.into.map(
      (s) =>
        `into ${s.part}: ${s.keys.length ? `${counted(s.keys)} keys` : "no key asked"}`,
    ),
    ...(door.into.length === 0 ? ["no link names it"] : []),
  ],
];

/** A link's lines: what it is, what it needs and why, and whose. */
const wayLines = (l: LinkLine) =>
  [
    `${l.line.what} to ${l.to}${l.to_part === "a" ? "" : l.to_part}: ${l.line.needs}`,
    l.line.why,
    [l.line.yours ? "yours" : "derived", l.line.guess && "guess"]
      .filter(Boolean)
      .join(", "),
  ].filter((s): s is string => !!s);

/** A pair's card: each way between them. */
export const linkSaid = (ways: LinkLine[]): Said => ways.map(wayLines);

/** The links between each pair of parts, one way, keyed: each pair draws
 * one arrow (landmark derive spec). */
export function pairs(links: LinkLine[]) {
  const by = new Map<string, LinkLine[]>();
  for (const l of links) {
    const key = `${l.from_room}:${l.from}>${l.to}:${l.to_part}`;
    by.set(key, [...(by.get(key) ?? []), l]);
  }
  return [...by.entries()];
}
