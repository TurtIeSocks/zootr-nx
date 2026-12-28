import type { StoreApi } from "zustand";
import { commands, type DevRoom, type DevSorted } from "@/bindings";
import { showZones } from "@/features/map-view/debug-layers";
import {
  type DrawnFrom,
  inTurn,
  keepDrew,
  offerUndo,
  settled,
} from "@/features/map-view/logic-edits";
import { clearOutline } from "@/features/map-view/outline-draft";
import { movedSaid } from "@/features/map-view/outline-moved";
import type { PanelState } from "@/features/map-view/panel-store";
import {
  floorOf,
  openPart,
  outlinesNow,
  type RoomAt,
  roomKey,
  roomsNow,
} from "@/features/map-view/rooms-data";
import { otherRooms } from "@/features/map-view/zone-ages";
import { call } from "@/lib/api";
import { partsOf, type Rings } from "@/lib/map/rings";
import { toast } from "@/lib/toast";
import type { OutlineDraft } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

type Panel = StoreApi<PanelState>;

/** Where a new zone goes: a room's leaf on a map, and the floor there. */
export type ZoneHome = Pick<OutlineDraft, "map" | "leaf" | "room" | "floor">;

/** What a new zone is called until it's named: the next number after the
 * highest one `rooms` has. */
export function newName(rooms: Pick<DevRoom, "part_name">[]) {
  const taken = rooms.map((r) =>
    Number(/^New Zone (\d+)$/.exec(r.part_name ?? "")?.[1] ?? 0),
  );
  return `New Zone ${Math.max(0, ...taken) + 1}`;
}

/** An outline as the save takes it: an area's is on its map's one floor. */
export const drawnAs = (home: Omit<ZoneHome, "room">, rings: Rings) => ({
  map: home.map,
  leaf: home.leaf,
  floor: home.floor ?? "1F",
  ...partsOf(rings),
});

/** `done`, then what `sorted` moved, if anything, on a save of `zones`
 * zones, and what of it had no floor to go by. */
export function said(panel: Panel, done: string, sorted: DevSorted, zones = 1) {
  const moved = movedSaid(sorted, floorOf(panel.getState()), zones);
  const { floorless } = sorted;
  return [
    done,
    moved,
    floorless.length > 0 &&
      `No floor there, sorted by the outline alone: ${floorless.join(", ")}`,
  ]
    .filter(Boolean)
    .join(". ");
}

/** Adds a zone of `rings` to `home`, named by number, and opens its card,
 * ready to name it. It's of both ages where the last zone set was.
 * Its spot is `at`, or where the room's label stands, and a corner with no
 * height is on the highest floor. */
export async function drawZone(
  panel: Panel,
  home: ZoneHome,
  rings: Rings,
  {
    at,
    note,
    ...from
  }: {
    at?: [number, number, number];
    /** What else its message says. */
    note?: string;
  } & DrawnFrom = {},
) {
  const { map, room } = home;
  const [rooms, spot] = await Promise.all([
    bothRooms(panel),
    at ?? labelOf(panel, room),
  ]);
  const name = newName(rooms);
  const both = useUi.getState().mapBothAges;
  const { zone, sorted } = await inTurn(() =>
    call(commands.devDrawZone(drawnAs(home, rings), name, spot, both)),
  );
  const drawn = { map, room, part: zone };
  keepDrew(sorted.edit, { zone: drawn, ...from });
  offerUndo(
    panel,
    withUnplaced(said(panel, noted(`${name} saved`, note), sorted), sorted),
    sorted.version,
  );
  await settled(panel, sorted.version);
  openNew(drawn);
}

/** Opens the card of `zone`, just made, ready to name it. */
export function openNew(zone: RoomAt) {
  showZones();
  useShell.setPath("pages.naming", roomKey(zone));
  openPart(zone);
}

/** The rooms of the map shown and of the other age's, whose names a new zone
 * keeps clear of: one of both ages is one name on the two. */
export async function bothRooms(panel: Panel) {
  const [{ rooms }, other] = await Promise.all([
    roomsNow(panel.getState()),
    otherRooms(panel.getState()),
  ]);
  return [...rooms, ...(other?.rooms ?? [])];
}

/** A zone to add. */
export interface NewZone {
  home: ZoneHome;
  rings: Rings;
  /** Its spot. */
  at: [number, number, number];
}

/** Adds each of `fresh`, named by number, as one save. */
export async function drawZones(panel: Panel, fresh: NewZone[]) {
  const first = newName(await bothRooms(panel));
  const from = Number(/\d+$/.exec(first)?.[0] ?? 1);
  const zones = fresh.map(({ home, rings, at }, i) => ({
    outline: drawnAs(home, rings),
    name: `New Zone ${from + i}`,
    at,
  }));
  const both = useUi.getState().mapBothAges;
  const sorted = await inTurn(
    () => call(commands.devDrawZones(zones, both)),
    `Saving ${zones.length} zones`,
  );
  await settled(panel, sorted.version);
  showZones();
  return sorted;
}

const noted = (done: string, note?: string) =>
  note ? `${done}. ${note}` : done;

/** `text`, then the entries a first outline had no position for. */
const withUnplaced = (text: string, { unplaced }: DevSorted) =>
  unplaced.length > 0
    ? `${text}. No position, left where they were: ${unplaced.join(", ")}`
    : text;

/** Where room `room`'s label stands on the map shown. */
async function labelOf(
  panel: Panel,
  room: number,
): Promise<[number, number, number]> {
  const { shapes } = await outlinesNow(panel.getState());
  const at = shapes.find((s) => s.room === room && s.part === "a")?.label;
  return [at?.[0] ?? 0, at?.[1] ?? 0, at?.[2] ?? 0];
}

/** Whether the draft is still the one being saved: a card's close drops
 * it. */
const saving = () => useShell.getState().pages?.outline?.saving;

/** Closes the draft's ring, once it has three corners, and saves it: a new
 * zone, or the first outline of one. A save that fails leaves it open. */
export async function closeRing(panel: Panel) {
  const draft = useShell.getState().pages?.outline;
  if (!draft || draft.saving || draft.ring.length < 3) return;
  useShell.setPath("pages.outline", { ...draft, saving: true });
  try {
    if (draft.zone === null)
      await drawZone(panel, draft, [draft.ring], { draft });
    else await outlineZone(panel, draft, draft.zone, [draft.ring], { draft });
    if (saving()) clearOutline();
  } catch (e) {
    if (saving()) useShell.setPath("pages.outline", draft);
    toast.error(e);
  }
}

/** Saves `rings` as the outline of zone `part` of `home`. */
export async function outlineZone(
  panel: Panel,
  home: ZoneHome,
  part: string,
  rings: Rings,
  { note, ...from }: { note?: string } & DrawnFrom,
) {
  const { map, room } = home;
  const outline = drawnAs(home, rings);
  const sorted = await inTurn(() =>
    call(commands.devOutlineZones([{ zone: part, outline }])),
  );
  keepDrew(sorted.edit, { zone: { map, room, part }, ...from });
  offerUndo(
    panel,
    withUnplaced(said(panel, noted("Outline saved", note), sorted), sorted),
    sorted.version,
  );
  await settled(panel, sorted.version);
}
