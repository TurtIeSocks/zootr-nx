import type { StoreApi } from "zustand";
import { commands, type DevRoom } from "@/bindings";
import { atWork } from "@/features/map-view/at-work";
import { showZones } from "@/features/map-view/debug-layers";
import {
  inTurn,
  keepDrew,
  offerUndo,
  settled,
} from "@/features/map-view/logic-edits";
import type { PanelState } from "@/features/map-view/panel-store";
import { nameOf } from "@/features/map-view/part-title";
import { isPart, type RoomAt } from "@/features/map-view/rooms-data";
import { closeRuler, NO_TOOL } from "@/features/map-view/ruler-tool";
import { bothRooms, openNew, said } from "@/features/map-view/zone-save";
import { call } from "@/lib/api";
import { type Corner, flat } from "@/lib/map/rings";
import { toast } from "@/lib/toast";
import type { PagesMoments, ZoneSplit } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** A zone being split in two along a line clicked across it on the 3D map
 * (auto paint spec, 4), in the shell store. */

const splitNow = () => useShell.getState().pages?.split;

/** Starts splitting `zone` of `map`. What else takes the map's clicks is put
 * away. */
export function openSplit(map: string, zone: DevRoom) {
  closeRuler();
  showZones();
  useShell.setPath("pages", (pages) => ({
    ...pages,
    ...NO_TOOL,
    picks: undefined,
    split: { map, zone, line: [] },
  }));
}

/** Drops the split, with its line. */
export function closeSplit() {
  if (splitNow()) useShell.setPath("pages.split", undefined);
}

/** Changes the split, if there's one that isn't being saved. */
function change(to: (split: ZoneSplit) => Partial<ZoneSplit>) {
  const split = splitNow();
  if (split && !split.saving)
    useShell.setPath("pages.split", { ...split, ...to(split) });
}

/** Adds a point at `p` to the line's end. */
export const addPoint = (p: Corner) =>
  change(({ line }) => ({ line: [...line, p] }));

/** Takes back the line's last point. */
export const undoPoint = () =>
  change(({ line }) => ({ line: line.slice(0, -1) }));

/** Whether `pages` has zone `at` being split. */
export const splits = (pages: PagesMoments | undefined, at: RoomAt) =>
  pages?.split?.map === at.map && isPart(pages.split.zone, at);

/** The halves the line makes, once they're read. */
export const halvesOf = (split: ZoneSplit | undefined) =>
  split?.would?.halves ?? NONE;

const NONE: never[] = [];

/** `split` as the backend takes it. */
const cutOf = ({ map, zone, line }: ZoneSplit) => ({
  map,
  leaf: zone.leaf,
  zone: zone.part,
  line: line.map(flat),
});

/** Reads what the line would make of the zone, none for a line of one point,
 * unless it changes meanwhile. */
export async function readHalves() {
  const split = splitNow();
  if (!split) return;
  const { line } = split;
  const would =
    line.length < 2
      ? undefined
      : await atWork("Reading the halves", () =>
          call(commands.devHalves(cutOf(split))),
        );
  change((now) => (now.line === line ? { would } : {}));
}

/** What the smaller half of a zone called `name` is called until it's named:
 * the same with the next number `rooms` doesn't have. */
export function halfName(name: string, rooms: Pick<DevRoom, "part_name">[]) {
  const [, stem = name, last = "1"] = /^(.*?)(?: (\d+))?$/.exec(name) ?? [];
  const taken = new Set(rooms.map((r) => r.part_name));
  let n = Number(last) + 1;
  while (taken.has(`${stem} ${n}`)) n++;
  return `${stem} ${n}`;
}

/** Splits the zone along its line, saved at once, and opens the smaller
 * half's card, ready to name it. One that fails keeps the line. */
export async function saveSplit(panel: StoreApi<PanelState>) {
  const split = splitNow();
  if (!split || split.saving || split.line.length < 2) return;
  const { map, zone } = split;
  change(() => ({ saving: true }));
  try {
    const name = halfName(nameOf(zone), await bothRooms(panel));
    const { zone: part, sorted } = await inTurn(
      () => call(commands.devCut(cutOf(split), name)),
      "Splitting the zone",
    );
    closeSplit();
    const whole = { map, room: zone.room, part: zone.part };
    const made = { ...whole, part };
    keepDrew(sorted.edit, { zone: made, whole });
    const done = `${name} split off ${nameOf(zone)}`;
    offerUndo(panel, said(panel, done, sorted), sorted.version);
    await settled(panel, sorted.version);
    openNew(made);
  } catch (e) {
    // Escape may have dropped it, or another started since.
    if (splitNow()?.saving) useShell.setPath("pages.split", split);
    toast.error(e);
  }
}
