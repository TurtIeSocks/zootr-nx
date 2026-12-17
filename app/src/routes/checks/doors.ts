import type { DoorKind, DoorRow } from "@/bindings";

/** A target's name, by id. The rows' ids are every target an exit can
 * take, each labelled by where it leads. */
export const targetName = (doors: DoorRow[], id: string) =>
  doors.find((d) => d.id === id)?.label ?? id;

/** Each kind's heading, in the order the groups show. */
export const KINDS: [DoorKind, string][] = [
  ["dungeon", "Dungeon Entrances"],
  ["overworld", "Overworld Entrances"],
  ["boss", "Boss Entrances"],
];
