import type {
  DevExit,
  DevLinkDraft,
  DevRoom,
  LinkLine,
  MapState,
} from "@/bindings";
import { linksInto } from "@/features/map-view/rooms-data";
import { isDungeon } from "@/lib/map/levels";

/** Where a zone's exits lead, and whether Link gets to them. */

/** What `exit` of `map` leads to, as the map names it: the area, or the
 * exit's own name where the map draws none. */
export function exitTo(state: MapState, map: string, exit: DevExit) {
  const drawn = state.areas.filter((a) => a.maps.includes(exit.to));
  // Two areas share a map where one is drawn on its own (the lake).
  const link = state.links.find((l) => l.map === map && l.to === exit.to);
  const area =
    drawn.find((a) => a.name === link?.to_area) ??
    drawn.find((a) => !isDungeon(a)) ??
    drawn[0];
  return (exit.to && area?.label) || exit.name;
}

/** Each place the exits of `zone` on `map` lead to, once. */
export const exitsTo = (state: MapState, map: string, zone: DevRoom) => [
  ...new Set(zone.exits.map((e) => exitTo(state, map, e))),
];

/** Whether none of `links` and `drafts` leads into `zone`. */
export const isCutOff = (
  zone: DevRoom,
  map: string,
  links: LinkLine[],
  drafts: DevLinkDraft[],
) =>
  linksInto(links, { map, room: zone.room, part: zone.part }).length === 0 &&
  !drafts.some((d) => d.at.to === zone.room && d.at.to_part === zone.part);
