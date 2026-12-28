import {
  type CheckAt,
  commands,
  type DevRoom,
  type DevRooms,
  type LinkLine,
  type RoomOutlines,
} from "@/bindings";
import { atWork } from "@/features/map-view/at-work";
import {
  type DevPick,
  openPick,
  pickKey,
  pickOf,
} from "@/features/map-view/dev-picks";
import { type PanelState, usePanel } from "@/features/map-view/panel-store";
import type { RoomsWhere } from "@/features/map-view/rooms";
import { call } from "@/lib/api";
import { inside, isDungeon } from "@/lib/map/levels";
import { type Loaded, useLoad } from "@/lib/use-load";

/** A part of a room on a map: the room itself, or a zone of it. */
export interface RoomAt {
  map: string;
  room: number;
  part: string;
}

/** Part `at` as a pick. */
export const partPick = ({ map, room, part }: RoomAt): DevPick => ({
  kind: "room",
  map,
  id: `${room}:${part}`,
});

/** The pick that opens part `at`'s card. */
export const roomKey = (at: RoomAt) => pickKey(partPick(at));

/** Opens part `at`'s card. */
export const openPart = (at: RoomAt) => openPick(partPick(at));

/** The part a pick names, or null for a pick of anything else. */
export function partOf(pick: DevPick | null): RoomAt | null {
  const [room, part] = pick?.kind === "room" ? pick.id.split(":") : [];
  return pick && room && part
    ? { map: pick.map, room: Number(room), part }
    : null;
}

/** The part picked, or null for a pick of anything else. */
export const roomOf = (picked: string) => partOf(pickOf(picked));

/** A part as a room file writes it: `12`, `12b`. */
export const partName = (room: number, part: string) =>
  part === "a" ? `${room}` : `${room}${part}`;

/** A part's own name, a room's its room's. */
const ownName = (r: DevRoom) =>
  r.part_name || (r.part === "a" ? r.name : null) || null;

/** How a card names part `part` of room `room` among `rooms`: by its name,
 * with its key after one that another has too, or its key alone. */
export function partLabel(rooms: DevRoom[], room: number, part: string) {
  const r = rooms.find((x) => x.room === room && x.part === part);
  const key = partName(room, part);
  const name = r && ownName(r);
  if (!name) return key;
  const alone = rooms.every((x) => x === r || ownName(x) !== name);
  return alone ? name : `${name} (${key})`;
}

/** Whether `room` is the part `at` names. */
export const isPart = (room: DevRoom, at: { room: number; part: string }) =>
  room.room === at.room && room.part === at.part;

/** Where `zone`'s name goes, if its outline shows on the map `where`. */
export function zoneSpot(zone: DevRoom, { floor, frame }: RoomsWhere) {
  if (!zone.label || (floor !== null && zone.floor !== floor)) return null;
  const [x, z] = [zone.label[0] ?? 0, zone.label[1] ?? 0];
  return !frame || inside(frame, x, z) ? { x, z } : null;
}

/** The links into part `at`, and out of it. */
export const linksInto = (links: LinkLine[], at: RoomAt) =>
  links.filter((l) => l.to === at.room && l.to_part === at.part);

export const linksOutOf = (links: LinkLine[], at: RoomAt) =>
  links.filter((l) => l.from_room === at.room && l.from === at.part);

/** A part's tint: rooms by number, as the ledger tints them, its parts
 * turned apart from each other, and this one by `more` degrees. */
export function tint(room: number, part: string, more = 0) {
  const turn = [...part].reduce((n, c) => n * 26 + c.charCodeAt(0) - 96, 0);
  return `hsl(${(room * 137.5 + turn * 47 + more) % 360} 55% 50%)`;
}

/** Rings as one SVG path, each closed. */
export const ringsPath = (rings: (number | null | undefined)[][][]) =>
  rings
    .map((ring) => `M${ring.map(([x, z]) => `${x ?? 0} ${z ?? 0}`).join("L")}Z`)
    .join("");

/** `load` by `name@version` (a map's, a place's), each key read once
 * while it's the name's latest, so every piece of the layer and the cards
 * can ask for it. A failed read is asked again next time. */
export function kept<T>(load: (map: string) => Promise<T>) {
  const last = new Map<string, { key: string; read: Promise<T> }>();
  return (key: string): Promise<T> => {
    const map = key.slice(0, key.lastIndexOf("@"));
    const had = last.get(map);
    if (had?.key === key) return had.read;
    const read = load(map);
    last.set(map, { key, read });
    read.catch(() => last.get(map)?.read === read && last.delete(map));
    return read;
  };
}

/** No map's rooms. */
const NO_ROOMS: DevRooms = { rooms: [], links: [] };

/** A map's rooms by `map@version`, none for no map. */
const loadRooms = kept(async (map) =>
  map ? call(commands.devMapRooms(map)) : NO_ROOMS,
);

/** No map's outlines. */
const NO_OUTLINES: RoomOutlines = {
  shapes: [],
  doors: [],
  switches: [],
  exits: [],
  landmarks: [],
};

/** A map's outlines by `map@version`, none for no map. */
const loadOutlines = kept(async (map) =>
  map
    ? atWork("Reading the zones", () => call(commands.devMapOutlines(map)))
    : NO_OUTLINES,
);

/** The version of the logic dev mode reads: each new one reads again. */
export const versionOf = (s: PanelState) => s.dev.logic?.version ?? 0;

/** The game map a panel shows at its level, if any. */
export const mapOf = (s: PanelState) =>
  s.state.areas.find((a) => a.name === s.level.area)?.maps[s.level.age] ?? null;

/** The floor panel `s` shows, none off a dungeon. */
export function floorOf(s: PanelState) {
  const area = s.state.areas.find((a) => a.name === s.level.area);
  return area && isDungeon(area) ? s.level.floor : null;
}

/** The version of the logic dev mode reads. */
export const useVersion = () => usePanel(versionOf);

/** Map `map`'s rooms and links, read again for each version of the logic,
 * none for no map. */
export function useRooms(map: string | null): Loaded<DevRooms> {
  const version = useVersion();

  return useLoad(loadRooms, `${map ?? ""}@${version}`, true);
}

/** Map `map`'s outlines and doors, read again for each version of the
 * logic, none for no map. */
export function useOutlines(map: string | null): Loaded<RoomOutlines> {
  const version = useVersion();

  return useLoad(loadOutlines, `${map ?? ""}@${version}`, true);
}

/** The game map the map around the caller shows at its level, if any. */
export const useLevelMap = () => usePanel(mapOf);

/** The rooms of the map panel `s` shows, as its layer and cards read them:
 * for a handler, which reads them when it runs. */
export const roomsNow = (s: PanelState) => roomsOf(s, mapOf(s) ?? "");

/** Map `map`'s rooms, by the logic panel `s` reads. */
export const roomsOf = (s: PanelState, map: string) =>
  loadRooms(`${map}@${versionOf(s)}`);

/** The outlines of the map panel `s` shows, for a handler too. */
export const outlinesNow = (s: PanelState) =>
  loadOutlines(`${mapOf(s) ?? ""}@${versionOf(s)}`);

/** Each check of `selected` in the room files of `rooms`, by leaf. */
export const checksIn = (rooms: DevRoom[], selected: Set<string>) => [
  ...new Map(
    rooms.flatMap((r) =>
      r.checks
        .filter((h) => selected.has(h))
        .map((hash): [string, CheckAt] => [
          `${r.leaf}:${hash}`,
          { leaf: r.leaf, hash },
        ]),
    ),
  ).values(),
];
