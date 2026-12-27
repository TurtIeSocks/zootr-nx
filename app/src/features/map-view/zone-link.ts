import type { StoreApi } from "zustand";
import { commands, type DevRoom } from "@/bindings";
import { inTurn, offerUndo, settled } from "@/features/map-view/logic-edits";
import type { PanelState } from "@/features/map-view/panel-store";
import { nameOf } from "@/features/map-view/part-title";
import { openPart, roomKey } from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";
import { toast } from "@/lib/toast";
import { useShell } from "@/stores/shell";

/** The links being saved: a second click on one's mark adds no other. */
const saving = new Set<string>();

/** Links zones `from` and `to` of `map`, which meet there: a walk both
 * ways that asks for nothing, with an Undo. Then `from`'s card opens at
 * it, to change. */
export async function linkZones(
  panel: StoreApi<PanelState>,
  map: string,
  from: DevRoom,
  to: DevRoom,
) {
  const key = [from, to].map((z) => roomKey({ map, ...z })).join();
  if (saving.has(key)) return;
  saving.add(key);
  try {
    const at = {
      leaf: from.leaf,
      from: from.part,
      to: to.room,
      to_part: to.part,
      via: "walk",
    };
    const free = { chips: [], rest: "always" };
    const { version } = await inTurn(() =>
      call(commands.devAddLink(at, free, "", true)),
    );
    offerUndo(panel, `${nameOf(from)} and ${nameOf(to)} linked`, version);
    await settled(panel, version);
    useShell.setPath("pages.cardFolds.links", true);
    useShell.setPath("pages.linked", `${to.room}:${to.part}:walk`);
    openPart({ map, ...from });
  } catch (e) {
    toast.error(e);
  } finally {
    saving.delete(key);
  }
}

/** Opens zone `from`'s card with a new link to `to` to fill in: another
 * way between two that are linked. */
export function startLink(map: string, from: DevRoom, to: DevRoom) {
  useShell.setPath("pages.cardFolds.links", true);
  openPart({ map, ...from });
  useShell.setPath("pages.linking", {
    from: roomKey({ map, ...from }),
    to: `${to.room}:${to.part}`,
  });
}
