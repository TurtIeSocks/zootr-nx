import { useCallback } from "react";
import type { StoreApi } from "zustand";
import { commands, type DevRoom } from "@/bindings";
import { inTurn, offerUndo, settled } from "@/features/map-view/logic-edits";
import type { PanelState } from "@/features/map-view/panel-store";
import type { RingActions } from "@/features/map-view/ring-handle";
import type { RoomsWhere } from "@/features/map-view/rooms";
import { roomKey, useRooms } from "@/features/map-view/rooms-data";
import { floorOn, useView3d } from "@/features/map-view/view-3d";
import { drawnAs, said } from "@/features/map-view/zone-save";
import { call } from "@/lib/api";
import {
  type Corner,
  cut,
  flat,
  moved,
  type Rings,
  ringsOf,
  slid,
  split,
} from "@/lib/map/rings";
import { toast } from "@/lib/toast";
import { useShell } from "@/stores/shell";

/** Changes to a zone's saved outline, each saved as it's made (map debug
 * tools spec, 3). One shows until the map reads the zone again, and another
 * made meanwhile builds on it. */

/** How many changes each zone has had. An older one's save leaves what
 * shows alone. */
const changes = new Map<string, number>();

/** The rings zone `key` shows in place of its saved ones, if it has any. */
export const useEdited = (key: string) =>
  useShell((s) => s.pages?.zoneEdits?.[key]);

const put = (key: string, rings?: Rings) =>
  useShell.setPath("pages.zoneEdits", (edits) => ({ ...edits, [key]: rings }));

/** `zone`'s outline on `map` as it shows now. */
const ringsNow = (map: string, zone: DevRoom) =>
  useShell.getState().pages?.zoneEdits?.[roomKey({ map, ...zone })] ??
  ringsOf(zone.outline, zone.heights);

/** The map and floor zones are on, no floor on an area's map. */
type Where = Pick<RoomsWhere, "map" | "floor">;

const onFloor = ({ floor }: Where, rooms: DevRoom[]) =>
  rooms.filter((z) => floor === null || z.floor === floor);

/** The outlines of the zones of `rooms` on the floor `where`, as they show
 * now: none of `but`'s. */
export const bordersOf = (
  where: Where,
  rooms: DevRoom[],
  but: DevRoom[] = [],
) =>
  onFloor(where, rooms)
    .filter((z) => !but.includes(z))
    .map((z) => ringsNow(where.map, z));

/** The outlines a zone drawn on `map` and `floor` snaps to, for a handler.
 * In 3D they're those of the floor under the pointer, at `p`. It subscribes
 * to the map's rooms, and is kept between reads of them. */
export function useBorders(map: string | null, floor: string | null) {
  const rooms = useRooms(map);
  const view = useView3d();

  const zones = rooms.status === "ok" ? rooms.data.rooms : null;

  return useCallback(
    (p?: Corner) =>
      map && zones
        ? bordersOf({ map, floor: floorOn(view, p, floor) }, zones)
        : [],
    [map, floor, zones, view],
  );
}

/** A corner of a zone's outline. */
interface ZoneCorner {
  zone: DevRoom;
  /** Its ring's place in the outline, and its place in the ring. */
  ring: number;
  i: number;
  /** It's on another floor than the one it's dragged with, and stays
   * there. */
  apart?: boolean;
}

/** How far apart two heights are to be two floors, in m. */
const STEP = 1;

/** How near two corners are to be one, in the map's units: a save rounds
 * them to a hundredth. */
const SAME = 0.02;

/** The corners that zones of `rooms` other than `zone` have at `p`. */
const sharedAt = (
  where: Where,
  rooms: DevRoom[],
  zone: DevRoom,
  [px, pz, py]: Corner,
): ZoneCorner[] =>
  onFloor(where, rooms)
    .filter((z) => z !== zone && z.drawn)
    .flatMap((z) =>
      ringsNow(where.map, z).flatMap((corners, ring) =>
        corners.flatMap(([x, y, high], i) => {
          if (Math.hypot(x - px, y - pz) >= SAME) return [];
          const level = Math.abs((high ?? NaN) - (py ?? NaN)) < STEP;
          return [{ zone: z, ring, i, apart: !level }];
        }),
      ),
    );

/** Shows `rings` as `zone`'s outline until a save of them is read back. */
function show(map: string, zone: DevRoom, rings: Rings) {
  const key = roomKey({ map, ...zone });
  changes.set(key, (changes.get(key) ?? 0) + 1);
  put(key, rings);
}

/** Saves `zones`' outlines on `map` as they show, in one save, and says
 * what was `done`, with an Undo. One changed again meanwhile shows on, and
 * its own save speaks for it. */
async function save(
  panel: StoreApi<PanelState>,
  map: string,
  zones: DevRoom[],
  done: string,
) {
  const mine = zones.map((zone) => {
    const key = roomKey({ map, ...zone });
    return { key, change: changes.get(key) };
  });
  const latest = () => mine.filter((m) => changes.get(m.key) === m.change);
  const outlines = zones.map((zone) => ({
    zone: zone.part,
    outline: drawnAs({ ...zone, map }, ringsNow(map, zone)),
  }));
  try {
    const sorted = await inTurn(() => call(commands.devOutlineZones(outlines)));
    if (latest().length === mine.length)
      offerUndo(panel, said(panel, done, sorted, zones.length), sorted.version);
    await settled(panel, sorted.version);
  } catch (e) {
    toast.error(e);
  } finally {
    for (const { key } of latest()) put(key);
  }
}

/** What the handles on `zone`'s outline do, one of `rooms`, which it snaps
 * to. The corners `along`, of the zones that share the one dragged, move
 * with it. */
export function zoneActions(
  panel: StoreApi<PanelState>,
  where: Where,
  zone: DevRoom,
  rooms: DevRoom[],
  along: ZoneCorner[] = [],
): RingActions {
  const { map } = where;
  const zones = [...new Set([zone, ...along.map((c) => c.zone)])];

  const now = () => ringsNow(map, zone);

  return {
    grab: (ring, i) => {
      const at = now()[ring]?.[i];
      const shared = at ? sharedAt(where, rooms, zone, at) : [];
      return zoneActions(panel, where, zone, rooms, shared);
    },
    borders: () => bordersOf(where, rooms, zones),
    move: (ring, i, p) => {
      const corners: ZoneCorner[] = [{ zone, ring, i }, ...along];
      for (const { zone: z, ring: k, i: j, apart } of corners) {
        const to = apart ? flat(p) : p;
        show(map, z, moved(ringsNow(map, z), k, j, to));
      }
    },
    split: (ring, i, p) => show(map, zone, split(now(), ring, i, p)),
    drop: (added) => {
      const many = zones.length > 1 ? ` in ${zones.length} zones` : "";
      void save(
        panel,
        map,
        zones,
        added ? "Corner added" : `Corner moved${many}`,
      );
    },
    cut: (ring, i) => {
      const rings = cut(now(), ring, i);
      if (!rings) {
        toast.info("An outline keeps at least 3 corners");
        return;
      }
      show(map, zone, rings);
      void save(panel, map, [zone], "Corner deleted");
    },
  };
}

/** What a drag of `zone`, one of `rooms`, does to it: it moves whole, and
 * alone, from where it shows now. */
export function zoneSlide(
  panel: StoreApi<PanelState>,
  where: Where,
  zone: DevRoom,
  rooms: DevRoom[],
) {
  const from = ringsNow(where.map, zone);

  return {
    /** Moves it by `by` from there, and `snap`s it to the other zones. */
    move: (by: Corner, snap: (rings: Rings, borders: Rings[]) => Rings) => {
      const to = snap(slid(from, by), bordersOf(where, rooms, [zone]));
      show(where.map, zone, to);
    },
    drop: () => void save(panel, where.map, [zone], "Zone moved"),
  };
}
