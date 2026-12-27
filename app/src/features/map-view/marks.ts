import type {
  DevRooms,
  DevSwitch,
  Landmark,
  LinkLine,
  RoomDoor,
} from "@/bindings";
import { doorLinks, type Hold, holdOf } from "@/features/map-view/door-links";
import { partLabel } from "@/features/map-view/rooms-data";

/** The layers' marks a hover card names: the dev layers', the switches a
 * card's lines and its ask draw, the game rooms' link dots, the floor
 * zones, the objects and the hookshot targets. */
export type MarkKind =
  | "landmark"
  | "door"
  | "switch"
  | "link"
  | "game-link"
  | "zone"
  | "object"
  | "hook";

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

/** What a door is called, by what holds it shut. */
export const DOOR_TITLE: Record<Hold, string> = {
  boss: "Boss door",
  key: "Small-key door",
  switch: "Door a switch opens",
  free: "Door",
};

/** The rooms or zones a door is between: `Main Hall <-> Staircase`. */
export const doorName = (door: RoomDoor, rooms: DevRooms["rooms"]) =>
  door.sides?.map((s) => partLabel(rooms, s.room, s.part)).join(" <-> ") ??
  "Leads off the map";

/** A door's card: what holds it shut, what it's between, what its links
 * need, and the keys a small-key door asks into each part. */
export function doorSaid(door: RoomDoor, { rooms, links }: DevRooms): Said {
  const { there, back } = doorLinks(door, links);
  const needs = [there, back].flatMap((l) =>
    l ? [`to ${partLabel(rooms, l.to, l.to_part)}: ${l.line.needs}`] : [],
  );
  return [
    [
      DOOR_TITLE[holdOf(door, links)],
      doorName(door, rooms),
      ...(needs.length ? needs : ["Not linked"]),
      ...door.into.map(
        (s) =>
          `into ${s.part}: ${s.keys.length ? `${counted(s.keys)} keys` : "no key asked"}`,
      ),
    ],
  ];
}

/** A switch as a card names it: its name, and the room or zone it's in. */
export interface SwitchAt {
  sw: DevSwitch;
  room: DevRooms["rooms"][number];
}

/** Switch `hash` among a map's `rooms`, if logic has an entry for it
 * there. */
export function switchAt(
  rooms: DevRooms["rooms"],
  hash: number,
): SwitchAt | undefined {
  for (const room of rooms) {
    const sw = room.switches.find((s) => s.hash === hash);
    if (sw) return { sw, room };
  }
}

/** A switch's card: its name, where it is, and what it needs. */
export const switchSaid = (
  { sw, room }: SwitchAt,
  { rooms }: DevRooms,
): Said => [
  [
    sw.name,
    `in ${partLabel(rooms, room.room, room.part)}`,
    `needs ${sw.needs}`,
  ],
];

/** Whether link `l` is of yours: drawn, or reviewed since derive guessed
 * it. The file of a hand-owned place holds both kinds. */
export const isYours = ({ line }: LinkLine) =>
  !line.guess && !line.at.path.endsWith(".derived.toml");

/** A link's lines: what it is, where it goes among `rooms`, what it needs and why, and whose. */
const wayLines = (l: LinkLine, rooms: DevRooms["rooms"]) =>
  [
    `${l.line.what} to ${partLabel(rooms, l.to, l.to_part)}: ${l.line.needs}`,
    l.line.why,
    [isYours(l) ? "yours" : "derived", l.line.guess && "guess"]
      .filter(Boolean)
      .join(", "),
  ].filter((s): s is string => !!s);

/** A pair's card: each way between them. */
export const linkSaid = (ways: LinkLine[], { rooms }: DevRooms): Said =>
  ways.map((l) => wayLines(l, rooms));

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
