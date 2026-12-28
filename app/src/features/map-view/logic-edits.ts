import type { StoreApi } from "zustand";
import { commands } from "@/bindings";
import { atWork } from "@/features/map-view/at-work";
import { clearOutline, startOutline } from "@/features/map-view/outline-draft";
import { closePaint, reopenPaint } from "@/features/map-view/paint-tool";
import type { PanelState } from "@/features/map-view/panel-store";
import {
  mapOf,
  openPart,
  type RoomAt,
  roomsNow,
  versionOf,
} from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";
import { toast } from "@/lib/toast";
import type { OutlineDraft, PaintMoments } from "@/stores/moments-pages";
import { useUi } from "@/stores/ui";

/** The map editor's saves of the logic: one at a time, each undone and
 * redone from its message or the keys. */

type Panel = StoreApi<PanelState>;

/** The last write asked for, done or not. */
let last: Promise<unknown> = Promise.resolve();

/** Runs `write` once those asked for before it are done. The map says `what`
 * until then. */
export function inTurn<T>(
  write: () => Promise<T>,
  what = "Saving",
): Promise<T> {
  const mine = atWork(what, () => last.then(write, write));
  last = mine.catch(() => {});
  return mine;
}

/** How long a new version of the logic is waited for, in milliseconds. */
const WAIT_MS = 5000;

/** Has `panel` read the logic again, and waits until the map's rooms are
 * those of `version`, unless debug goes off or it takes too long. */
export async function settled(panel: Panel, version: number) {
  panel.getState().dev.reload?.();
  await new Promise<void>((done) => {
    const end = () => {
      clearTimeout(late);
      stop();
      done();
    };
    const check = (s: PanelState) => {
      if (!s.dev.on || versionOf(s) >= version) end();
    };
    const late = setTimeout(() => end(), WAIT_MS);
    const stop = panel.subscribe(check);
    check(panel.getState());
  });
  await roomsNow(panel.getState()).catch(() => {});
}

/** What a zone's outline came of, none where floor zones made it: its
 * corners as drawn, or its paint. */
export interface DrawnFrom {
  draft?: OutlineDraft;
  paint?: PaintMoments;
}

/** A zone drawn or deleted, as an undo of its save takes it up again. */
interface Drew extends DrawnFrom {
  zone: RoomAt;
  /** The save deleted it. */
  deleted?: boolean;
  /** The zone it was split off, which an undo opens. */
  whole?: RoomAt;
}

/** Each of this window's by its save's id. */
const drew = new Map<number, Drew>();

/** Keeps how save `edit` came to be. */
export const keepDrew = (edit: number, how: Drew) => drew.set(edit, how);

/** Undoes the last save of the logic, or with `redo` makes the last one
 * undone again. A zone's outline goes back to being drawn, its ring open or
 * its paint out, and a redo closes it again, while its map is shown. */
export async function turnEdit(panel: Panel, redo = false) {
  try {
    const turn = await inTurn(
      () => call(commands.devUndo(redo)),
      redo ? "Redoing" : "Undoing",
    );
    if (!turn) {
      toast.info(`There's nothing to ${redo ? "redo" : "undo"}`);
      return;
    }
    toast.success(`${redo ? "Redid" : "Undid"} the ${turn.what}`);
    await settled(panel, turn.version);
    const how = drew.get(turn.edit);
    if (!how || how.zone.map !== mapOf(panel.getState())) return;
    const { draft, paint } = how;
    if (redo) {
      clearOutline();
      closePaint();
    } else if (draft) startOutline({ ...draft, future: ["saved"] });
    // The flat map has no ground to paint.
    else if (paint && useUi.getState().mapThree) reopenPaint(paint);
    // A new zone goes with its undo, and one deleted with its redo, so its
    // room's card opens in its place, or the zone's it was split off.
    const old = draft?.zone ?? paint?.zone?.part;
    const gone = how.deleted ? redo : !redo && old !== how.zone.part;
    openPart(gone ? (how.whole ?? { ...how.zone, part: "a" }) : how.zone);
  } catch (e) {
    toast.error(e);
  }
}

/** Says `text` of the save that made `version` of the logic, with an Undo.
 * The next change to the logic takes it away. */
export function offerUndo(panel: Panel, text: string, version: number) {
  const id = toast.success(text, {
    lasting: true,
    action: { label: "Undo", run: () => void turnEdit(panel) },
  });
  const stop = panel.subscribe((s) => {
    if (versionOf(s) <= version) return;
    stop();
    toast.dismiss(id);
  });
}
