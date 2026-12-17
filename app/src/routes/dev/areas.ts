import type { Arrival } from "@/bindings";
import { hasAll, words } from "@/lib/matching";

/** Arrivals under their heading. */
export interface Area {
  area: string;
  spots: Arrival[];
}

/** The heading the dungeons share. */
const DUNGEONS = "Dungeons";

/** A map name's age suffix. */
const AGED = /_(Child|Adult)$/;

/** A map's name without its `_Child` or `_Adult`. */
export function area(map: string) {
  return map.replace(AGED, "");
}

/** Whether a map is the child one, the adult one, or either age's. */
export function mapAge(map: string): "child" | "adult" | undefined {
  const age = AGED.exec(map)?.[1];
  if (!age) return undefined;
  return age === "Child" ? "child" : "adult";
}

/** Link's age from the game's child flag, unknown while it isn't read. */
export function ageOf(
  child: boolean | undefined,
): "child" | "adult" | undefined {
  return child === undefined ? undefined : child ? "child" : "adult";
}

/** The map of an arrival's `MAP/SPOT`. */
export const mapOf = (place: string) => place.split("/")[0] ?? place;

/** An arrival's name where its heading doesn't show: its area's too. */
export const title = ({ area, name }: Arrival) =>
  area ? `${area} · ${name}` : name;

/** What a search finds an arrival by: the names shown, and the game's. */
export const searched = (a: Arrival) =>
  `${a.area ?? DUNGEONS} ${a.name} ${a.place}`;

/** The arrivals a kept list of `MAP/SPOT`s names, in its order. One the
 * game doesn't list shows by its own name. */
export function named(kept: string[], arrivals: Arrival[]): Arrival[] {
  const known = new Map(arrivals.map((a) => [a.place, a]));
  return kept.map(
    (place) =>
      known.get(place) ?? {
        place,
        area: area(mapOf(place)),
        name: place.split("/")[1] ?? place,
      },
  );
}

/** What `map` is called: its area, or its dungeon. One with no arrival
 * keeps the game's own name. */
export function mapName(map: string, arrivals: Arrival[]): string {
  const here = arrivals.find((a) => area(mapOf(a.place)) === area(map));
  return here ? (here.area ?? here.name) : area(map);
}

/** The arrivals for Link's age, both ages when it's unknown, in their
 * order, that hold every word of the query. */
export function spots(
  arrivals: Arrival[],
  child: boolean | undefined,
  query: string,
): Arrival[] {
  const want = ageOf(child);
  const ws = words(query);
  return arrivals.filter((a) => {
    const age = mapAge(mapOf(a.place));
    return (!want || !age || age === want) && hasAll(searched(a), ws);
  });
}

/** `spots`, grouped by heading in their order, the one holding the map
 * Link is in (`here`) first. */
export function areas(
  arrivals: Arrival[],
  child: boolean | undefined,
  query: string,
  here?: string,
): Area[] {
  const byArea = new Map<string, Arrival[]>();
  for (const s of spots(arrivals, child, query)) {
    const heading = s.area ?? DUNGEONS;
    byArea.set(heading, [...(byArea.get(heading) ?? []), s]);
  }
  const holds = (group: Arrival[]) =>
    here !== undefined &&
    group.some((s) => area(mapOf(s.place)) === area(here));
  return [...byArea]
    .map(([area, spots]) => ({ area, spots }))
    .sort((a, b) => Number(holds(b.spots)) - Number(holds(a.spots)));
}
