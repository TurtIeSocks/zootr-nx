import type { StoreApi } from "zustand";
import { commands } from "@/bindings";
import {
  inTurn,
  keepDrew,
  offerUndo,
  settled,
} from "@/features/map-view/logic-edits";
import type { PanelState } from "@/features/map-view/panel-store";
import {
  isPart,
  mapOf,
  openPart,
  partName,
  roomOf,
  roomsNow,
} from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";
import { toast } from "@/lib/toast";
import { useChecks } from "@/stores/checks";

/** Deletes the zone whose card is open, where it's one drawn on the map
 * shown, with an Undo, and opens its room's card in its place. One the
 * writer refuses, as while a link names it, stays open. */
export async function deleteOpenZone(panel: StoreApi<PanelState>) {
  const at = roomOf(useChecks.getState().picked ?? "");
  if (!at || at.map !== mapOf(panel.getState())) return;
  try {
    const { rooms } = await roomsNow(panel.getState());
    const zone = rooms.find((r) => isPart(r, at));
    if (at.part === "a" || !zone?.drawn || !zone.outline.length) return;
    openPart({ ...at, part: "a" });
    const gone = await inTurn(() =>
      call(commands.devDeleteZone(zone.leaf, zone.part)),
    ).catch((e) => {
      openPart(at);
      throw e;
    });
    keepDrew(gone.edit, { zone: at, deleted: true });
    const name = zone.part_name ?? `Zone ${partName(at.room, at.part)}`;
    offerUndo(panel, `${name} deleted`, gone.version);
    await settled(panel, gone.version);
  } catch (e) {
    toast.error(e);
  }
}
