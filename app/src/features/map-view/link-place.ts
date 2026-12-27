import type { StoreApi } from "zustand";
import { commands } from "@/bindings";
import { atOf } from "@/features/map-view/links";
import { inTurn, offerUndo, settled } from "@/features/map-view/logic-edits";
import type { PanelState } from "@/features/map-view/panel-store";
import type { ShownArrow } from "@/features/map-view/rooms";
import { call } from "@/lib/api";
import type { Ends } from "@/lib/map/arrows";
import { type Corner, flat } from "@/lib/map/rings";
import { nearestIn } from "@/lib/map/snap";
import { toast } from "@/lib/toast";
import { useShell } from "@/stores/shell";

/** Where an arrow's ends are put by hand (map debug tools spec, "Placed
 * arrows"), shown from the shell store until the map reads its link
 * again. */

const pathTo = ({ from, key }: ShownArrow) => `${from.map} ${key}`;

const put = (arrow: ShownArrow, ends?: Ends) =>
  useShell.setPath("pages.linkEnds", (all) => ({
    ...all,
    [pathTo(arrow)]: ends,
  }));

const now = (arrow: ShownArrow) =>
  useShell.getState().pages?.linkEnds?.[pathTo(arrow)];

/** Moves end `i` of `arrow`, whose ends are at `ends`, to `p`, or as near
 * as its zone lets it. */
export function moveEnd(arrow: ShownArrow, ends: Ends, i: 0 | 1, p: Corner) {
  const { rings } = i === 0 ? arrow.from : arrow.to;
  const at = rings.length > 0 ? nearestIn(rings, p) : p;
  put(arrow, i === 0 ? [at, ends[1]] : [ends[0], at]);
}

/** Saves `arrow`'s ends as they show, with an Undo. One moved again
 * meanwhile shows on, and its own save speaks for it. */
export async function saveEnds(panel: StoreApi<PanelState>, arrow: ShownArrow) {
  const ends = now(arrow);
  const [link] = arrow.ways;
  if (!ends || !link) return;
  const latest = () => now(arrow) === ends;
  try {
    const { version } = await inTurn(() =>
      call(commands.devPlaceLink(atOf(link), [flat(ends[0]), flat(ends[1])])),
    );
    if (latest()) offerUndo(panel, "Arrow moved", version);
    await settled(panel, version);
  } catch (e) {
    toast.error(e);
  } finally {
    if (latest()) put(arrow);
  }
}
