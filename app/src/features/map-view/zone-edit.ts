import type { StoreApi } from "zustand";
import { commands, type DevRoom } from "@/bindings";
import { inTurn, offerUndo, settled } from "@/features/map-view/logic-edits";
import type { PanelState } from "@/features/map-view/panel-store";
import type { RingActions } from "@/features/map-view/ring-handle";
import { roomKey } from "@/features/map-view/rooms-data";
import { drawnAs, said } from "@/features/map-view/zone-save";
import { call } from "@/lib/api";
import { cut, moved, type Rings, ringsOf, split } from "@/lib/map/rings";
import { toast } from "@/lib/toast";
import { useShell } from "@/stores/shell";

/** Changes to a zone's saved outline, each saved as it's made (map debug
 * tools spec, 3). One shows until the map reads the zone again, and another
 * made meanwhile builds on it. */

/** The last change made. An older one's save leaves what shows alone. */
let latest = 0;

/** The rings zone `key` shows in place of its saved ones, if it has any. */
export const useEdited = (key: string) =>
  useShell((s) =>
    s.pages?.zoneEdit?.zone === key ? s.pages.zoneEdit.rings : undefined,
  );

/** What the handles on `zone`'s outline on `map` do. */
export function zoneActions(
  panel: StoreApi<PanelState>,
  map: string,
  zone: DevRoom,
): RingActions {
  const key = roomKey({ map, ...zone });

  const now = () => {
    const edit = useShell.getState().pages?.zoneEdit;
    return edit?.zone === key ? edit.rings : ringsOf(zone.outline);
  };

  const show = (rings: Rings) => {
    latest++;
    useShell.setPath("pages.zoneEdit", { zone: key, rings });
  };

  /** Saves what shows, saying what was `done`, with an Undo. */
  const save = async (done: string) => {
    const mine = latest;
    const outline = drawnAs({ ...zone, map }, now());
    try {
      const sorted = await inTurn(() =>
        call(commands.devOutlineZone(outline, zone.part)),
      );
      if (mine !== latest) return;
      offerUndo(panel, said(panel, done, sorted), sorted.version);
      await settled(panel, sorted.version);
    } catch (e) {
      toast.error(e);
    } finally {
      if (mine === latest) useShell.setPath("pages.zoneEdit", undefined);
    }
  };

  return {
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
