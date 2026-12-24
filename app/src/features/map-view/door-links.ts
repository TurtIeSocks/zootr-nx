import type { Chip, DevRoom, DoorEnd, LinkLine, RoomDoor } from "@/bindings";

/** Which of the links between a door's two sides is the door's own, best
 * first: the rest are ways round it (a hover over it, a hole beside it). */
const VIA = ["door", "walk", "step"];

/** The rule a way reads as closed for good. */
const NEVER = "never";

/** The links of a map through one door (draw the logic spec, 6). */
export interface DoorLinks {
  /** From its first side to its second, and back: none where no link
   * says so. */
  there?: LinkLine;
  back?: LinkLine;
  /** The others between its two rooms, and those that ask its small key. */
  others: LinkLine[];
}

const leaves = (l: LinkLine, end: DoorEnd) =>
  l.from_room === end.room && l.from === end.part;
const enters = (l: LinkLine, end: DoorEnd) =>
  l.to === end.room && l.to_part === end.part;

/** Whether `l` asks the small key of a door locked by `lock`. */
const asksKey = (l: LinkLine, lock: string | null) =>
  l.names.some((c) => c.kind === "key" && c.door === lock);

/** How well `l` stands for a door, least best. */
function rank(l: LinkLine) {
  const via = VIA.indexOf(l.via);
  return (l.line.needs === NEVER ? 100 : 0) + (via < 0 ? VIA.length : via);
}

/** The best of `links` for a door, one going way `via` before the rest. */
const best = (links: LinkLine[], via?: string) =>
  [...links].sort(
    (a, b) =>
      Number(b.via === via) - Number(a.via === via) || rank(a) - rank(b),
  )[0];

/** `door`'s links among its map's: the one each way between what its two
 * sides stand in, and what else joins its rooms or asks its key. */
export function doorLinks(door: RoomDoor, links: LinkLine[]): DoorLinks {
  const [a, b] = door.sides ?? [];
  const between = (from?: DoorEnd, to?: DoorEnd) =>
    from && to ? links.filter((l) => leaves(l, from) && enters(l, to)) : [];
  const out = best(between(a, b));
  const back = best(between(b, a), out?.via);
  // A pair goes one way both ways: the first is as good as its way back.
  const there = best(between(a, b), back?.via);
  const rooms = (l: LinkLine) =>
    a && b && a.room !== b.room
      ? (l.from_room === a.room && l.to === b.room) ||
        (l.from_room === b.room && l.to === a.room)
      : false;
  return {
    there,
    back,
    others: links.filter(
      (l) => l !== there && l !== back && (rooms(l) || asksKey(l, door.lock)),
    ),
  };
}

/** The switches a door waits for: those every way through it names. */
export function doorSwitches(door: RoomDoor, links: LinkLine[]): number[] {
  const { there, back, others } = doorLinks(door, links);
  const own = [there, back].filter((l) => l !== undefined);
  return switchesOf(
    (own.length ? own : others.filter((l) => asksKey(l, door.lock))).flatMap(
      (l) => l.names,
    ),
  );
}

/** The switches among `chips`, each once. */
export const switchesOf = (chips: Chip[]) => [
  ...new Set(chips.flatMap((c) => (c.kind === "switch" ? [c.hash] : []))),
];

/** What holds a door shut, as its mark shows it. */
export type Hold = "boss" | "key" | "switch" | "free";

/** What holds `door` shut: its own lock first, whatever its rule says. */
export function holdOf(door: RoomDoor, links: LinkLine[]): Hold {
  if (door.boss) return "boss";
  if (door.lock !== null) return "key";
  return doorSwitches(door, links).length > 0 ? "switch" : "free";
}

/** The part a door's side stands in, among a map's. */
export const endOf = (rooms: DevRoom[], end: DoorEnd | undefined) =>
  rooms.find((r) => r.room === end?.room && r.part === end.part);
