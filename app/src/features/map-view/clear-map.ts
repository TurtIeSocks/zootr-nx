import type { StoreApi } from "zustand";
import { commands, type DevClears } from "@/bindings";
import { closeCard } from "@/features/map-view/dev-picks";
import { dropDrawn } from "@/features/map-view/outline-draft";
import type { PanelState } from "@/features/map-view/panel-store";
import { mapOf, roomOf, versionOf } from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";
import { count } from "@/lib/format";
import { areaOf, isDungeon } from "@/lib/map/levels";
import { toast } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import type { Clearing } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** Clearing the map shown of its zones (draw the logic spec, 5): every
 * floor of a dungeon, or an area at the age shown. */

const put = (next: Clearing | undefined) =>
  useShell.setPath("pages.clearing", next);

/** Closes the dialog. */
export const keepZones = () => put(undefined);

/** The map panel `s` shows, by name: a room plan's is its host's. */
function labelOf({ state, level }: PanelState) {
  const shown = areaOf(state, level);
  const area = state.areas.find((a) => a.name === shown?.host) ?? shown;
  if (!area) return "";
  if (isDungeon(area)) return area.label;
  return `${area.label} (${level.age === 0 ? "child" : "adult"})`;
}

/** Asks about clearing the map panel `s` shows, with what it takes away. */
export async function askClear(s: PanelState) {
  const map = mapOf(s);
  if (!map) return;
  const label = labelOf(s);
  const takes = await call(commands.devClears(map));
  if (takes.zones + takes.links > 0) put({ map, label, takes });
  else toast.info(`${label} has nothing to clear`);
}

/** What a clear takes: "36 zones, 4 of them drawn, and 19 links, 2
 * reviewed". */
export function taken({ zones, drawn, links, reviewed }: DevClears) {
  const hers = drawn > 0 ? `, ${drawn} of them drawn,` : "";
  const read = reviewed > 0 ? `, ${reviewed} reviewed` : "";
  return `${count(zones, "zone")}${hers} and ${count(links, "link")}${read}`;
}

/** Clears the map asked about, with a toast to undo it, which the next
 * change to the logic takes away. */
export async function clearMap(
  panel: StoreApi<PanelState>,
  { map, label }: Clearing,
) {
  const version = await call(commands.devClearMap(map));
  put(undefined);
  dropDrawn(map);
  const open = roomOf(useChecks.getState().picked ?? "");
  if (open?.map === map && open.part !== "a") closeCard();

  const id = toast.success(`Cleared ${label}`, {
    lasting: true,
    action: { label: "Undo", run: () => void undo(label) },
  });
  const stop = panel.subscribe((s) => {
    if (versionOf(s) <= version) return;
    stop();
    toast.dismiss(id);
  });
}

/** Puts back what the last clear took. */
async function undo(label: string) {
  try {
    await call(commands.devUndoClear());
    toast.success(`${label} is as it was`);
  } catch (e) {
    toast.error(e);
  }
}
