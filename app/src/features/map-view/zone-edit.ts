import { useCallback } from "react";
import type { StoreApi } from "zustand";
import { commands, type DevRoom } from "@/bindings";
import { inTurn, offerUndo, settled } from "@/features/map-view/logic-edits";
import type { PanelState } from "@/features/map-view/panel-store";
import type { RingActions } from "@/features/map-view/ring-handle";
import type { RoomsWhere } from "@/features/map-view/rooms";
import { roomKey, useRooms } from "@/features/map-view/rooms-data";
import { drawnAs, said } from "@/features/map-view/zone-save";
import { call } from "@/lib/api";
import { cut, moved, type Rings, ringsOf, split } from "@/lib/map/rings";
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
  ringsOf(zone.outline);

/** The outlines of `map`'s zones on `floor`, or on an area's one floor, as
 * they show now: `but` one, if named. */
export const bordersOf = (
  { map, floor }: Pick<RoomsWhere, "map" | "floor">,
  rooms: DevRoom[],
  but?: DevRoom,
) =>
  rooms
    .filter((z) => z !== but && (floor === null || z.floor === floor))
    .map((z) => ringsNow(map, z));

/** The outlines a zone drawn on `map` and `floor` snaps to, for a handler.
 * It subscribes to the map's rooms, and is kept between reads of them. */
export function useBorders(map: string | null, floor: string | null) {
  const rooms = useRooms(map);

  const zones = rooms.status === "ok" ? rooms.data.rooms : null;

  return useCallback(
    () => (map && zones ? bordersOf({ map, floor }, zones) : []),
    [map, floor, zones],
  );
}

/** What the handles on `zone`'s outline do, one of `rooms`, which it snaps
 * to. */
export function zoneActions(
  panel: StoreApi<PanelState>,
  { map, floor }: Pick<RoomsWhere, "map" | "floor">,
  zone: DevRoom,
  rooms: DevRoom[],
): RingActions {
  const key = roomKey({ map, ...zone });

  const now = () => ringsNow(map, zone);

  const show = (rings: Rings) => {
    changes.set(key, (changes.get(key) ?? 0) + 1);
    put(key, rings);
  };

  /** Saves what shows, saying what was `done`, with an Undo. */
  const save = async (done: string) => {
    const mine = changes.get(key);
    const outline = drawnAs({ ...zone, map }, now());
    try {
      const sorted = await inTurn(() =>
        call(commands.devOutlineZone(outline, zone.part)),
      );
      if (mine !== changes.get(key)) return;
      offerUndo(panel, said(panel, done, sorted), sorted.version);
      await settled(panel, sorted.version);
    } catch (e) {
      toast.error(e);
    } finally {
      if (mine === changes.get(key)) put(key);
    }
  };

  return {
    borders: () => bordersOf({ map, floor }, rooms, zone),
    move: (ring, i, p) => show(moved(now(), ring, i, p)),
    split: (ring, i, p) => show(split(now(), ring, i, p)),
    drop: (added) => void save(added ? "Corner added" : "Corner moved"),
    cut: (ring, i) => {
      const rings = cut(now(), ring, i);
      if (!rings) {
        toast.info("An outline keeps at least 3 corners");
        return;
      }
      show(rings);
      void save("Corner deleted");
    },
  };
}
