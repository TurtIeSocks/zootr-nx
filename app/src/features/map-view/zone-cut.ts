import type { StoreApi } from "zustand";
import { commands, type DevRoom } from "@/bindings";
import { offerUndo } from "@/features/map-view/offer-undo";
import { KEEPS_THREE } from "@/features/map-view/outline-draft";
import { movedSaid } from "@/features/map-view/outline-moved";
import type { PanelState } from "@/features/map-view/panel-store";
import { floorOf } from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";
import { cut, ringsOf } from "@/lib/map/rings";
import { toast } from "@/lib/toast";

/** The outlines a delete was already saved from. Until the map reads the
 * zone again, another would put that corner back. */
const spent = new WeakSet<DevRoom["outline"]>();

/** Deletes corner `i` of ring `ring` from `zone`'s saved outline in `map`,
 * and saves it (map debug tools spec, 3), with an Undo. */
export async function cutZoneCorner(
  panel: StoreApi<PanelState>,
  map: string,
  zone: DevRoom,
  [ring, i]: [number, number],
) {
  if (spent.has(zone.outline)) return;
  const rings = cut(ringsOf(zone.outline), ring, i);
  if (!rings) {
    toast.info(KEEPS_THREE);
    return;
  }
  spent.add(zone.outline);
  const floor = floorOf(panel.getState());
  try {
    const sorted = await call(
      commands.devOutlineZone(
        map,
        zone.leaf,
        zone.part,
        rings,
        zone.floor ?? "1F",
      ),
    );
    offerUndo(panel, {
      text: `Corner deleted. ${movedSaid(sorted, floor)}`,
      undone: "The corner is back",
      version: sorted.version,
    });
  } catch (e) {
    spent.delete(zone.outline);
    toast.error(e);
  }
}
