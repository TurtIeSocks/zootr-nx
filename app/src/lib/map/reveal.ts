import type { Area, Unseen } from "@/bindings";
import { isDungeon } from "@/lib/map/levels";

/** How much of the map shows, as the game's pause map would: everything,
 * dungeons once their map is found, or that and only areas visited. */
export type Reveal = "all" | "mapped" | "visited";

export const REVEALS = [
  { id: "all", label: "All" },
  { id: "mapped", label: "Mapped" },
  { id: "visited", label: "Visited" },
] as const satisfies readonly { id: Reveal; label: string }[];

/** What each step leaves out, for under its picker. */
export const REVEAL_NOTES: Record<Reveal, string> = {
  all: "Every area and dungeon shows",
  mapped: "A dungeon shows once Link finds its map",
  visited: "A dungeon shows once Link finds its map, an area once he's been",
};

/** The areas, by name, that `reveal` leaves out given `unseen`. A dungeon
 * goes by its map alone, as the game's does, and a room plan with its
 * host. */
export function hiddenAreas(
  areas: Area[],
  reveal: Reveal,
  unseen: Unseen,
): Set<string> {
  if (reveal === "all") return new Set();
  const out = new Set(
    areas
      .filter((a) => a.host === null)
      .filter((a) =>
        isDungeon(a)
          ? !!a.maps[0] && unseen.unmapped.includes(a.maps[0])
          : reveal === "visited" && unseen.unvisited.includes(a.name),
      )
      .map((a) => a.name),
  );
  for (const a of areas) if (a.host && out.has(a.host)) out.add(a.name);
  return out;
}
