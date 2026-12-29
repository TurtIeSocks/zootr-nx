import type { StoreApi } from "zustand";
import { commands, type DevClears } from "@/bindings";
import { closeCard } from "@/features/map-view/dev-picks";
import { inTurn, offerUndo } from "@/features/map-view/logic-edits";
import { dropDrawn } from "@/features/map-view/outline-draft";
import type { PanelState } from "@/features/map-view/panel-store";
import { mapOf, roomOf } from "@/features/map-view/rooms-data";
import { ageOf, otherMap, shownArea } from "@/features/map-view/shown-area";
import { call } from "@/lib/api";
import { count } from "@/lib/format";
import { toast } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import type { ClearedMap, Clearing } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

/** Clearing the map shown of its zones (map debug tools spec, 5): every
 * floor of a dungeon, or an area at the age shown, and at the other too
 * where that's ticked. */

const put = (next: Clearing | undefined) =>
  useShell.setPath("pages.clearing", next);

/** Closes the dialog. */
export const keepZones = () => put(undefined);

const some = ({ zones, links, drafts, shapes }: DevClears) =>
  zones + links + drafts + shapes > 0;

/** Asks about clearing the map panel `s` shows, with what it takes away. */
export async function askClear(s: PanelState) {
  const map = mapOf(s);
  const area = shownArea(s);
  if (!map || !area) return;
  const [takes, other] = await Promise.all([
    call(commands.devClears(map)),
    otherAge(s),
  ]);
  const shown = { map, age: ageOf(s, area), takes };
  const clearing = { area: area.label, shown, other };
  if (some(takes)) put(clearing);
  else toast.info(`${labelOf(area.label, [shown])} has nothing to clear`);
}

/** The other age's map, where there's something to clear on it. One the
 * logic has no rooms for yet has nothing. */
async function otherAge(s: PanelState): Promise<ClearedMap | null> {
  const area = shownArea(s);
  const other = area && otherMap(s, area);
  if (!other) return null;
  const takes = await commands.devClears(other.map);
  if (takes.status !== "ok" || !some(takes.data)) return null;
  return { ...other, takes: takes.data };
}

/** The maps `clearing` clears, `both` ages' or the one shown. */
export const mapsOf = ({ shown, other }: Clearing, both: boolean) =>
  both && other ? [shown, other] : [shown];

/** `area` with the age of the map cleared, or both. */
export function labelOf(area: string, maps: ClearedMap[]) {
  const [first, second] = maps;
  if (second) return `${area} (both ages)`;
  return first?.age ? `${area} (${first.age})` : area;
}

const sum = (maps: ClearedMap[], of: (takes: DevClears) => number) =>
  maps.reduce((all, m) => all + of(m.takes), 0);

/** What a clear takes: "36 zones, 4 of them drawn, and 19 links inside
 * them, 2 reviewed, 3 more unreviewed drafts, and the shapes of 2 that
 * stay". */
export function taken(maps: ClearedMap[]) {
  const zones = sum(maps, (t) => t.zones);
  const drawn = sum(maps, (t) => t.drawn);
  const reviewed = sum(maps, (t) => t.reviewed);
  const hers = drawn > 0 ? `, ${drawn} of them drawn,` : "";
  const read = reviewed > 0 ? `, ${reviewed} reviewed` : "";
  const links = count(
    sum(maps, (t) => t.links),
    "link",
  );
  const drafts = sum(maps, (t) => t.drafts);
  const across =
    drafts > 0 ? `, ${count(drafts, "more unreviewed draft")}` : "";
  const fetched = sum(maps, (t) => t.fetched);
  const far =
    fetched > 0 ? `, ${count(fetched, "check")} fetched from afar` : "";
  const shapes = sum(maps, (t) => t.shapes);
  const off = shapes > 0 ? `, and the shapes of ${shapes} that stay` : "";
  return `${count(zones, "zone")}${hers} and ${links} inside them${read}${across}${far}${off}`;
}

/** What a clear leaves, and why. */
export interface Stay {
  what: string;
  why: string;
}

/** What stays, the grottos then each place by name. Of two ages, each says
 * which it's on. */
export function staying(maps: ClearedMap[]): Stay[] {
  const grottos = maps.map(({ age, takes }) => ({
    age,
    all: takes.grottos > 0 ? [count(takes.grottos, "grotto")] : [],
  }));
  const regions = maps.map(({ age, takes }) => ({ age, all: takes.regions }));
  return [
    ...named(grottos).map((what) => ({ what, why: "a place of its own" })),
    ...named(regions).map((what) => ({
      what,
      why: "logic rules use its name",
    })),
  ];
}

/** Every name once, with the ages it's of when there are two. */
function named(maps: { age: string | null; all: string[] }[]) {
  const names = [...new Set(maps.flatMap((m) => m.all))];
  if (maps.length < 2) return names;
  return names.map((name) => {
    const on = maps.filter((m) => m.all.includes(name));
    const ages = on.length > 1 ? "both ages" : on[0]?.age;
    return `${name} (${ages})`;
  });
}

/** Clears what was asked about, with a toast to undo it, which the next
 * change to the logic takes away. */
export async function clearMap(
  panel: StoreApi<PanelState>,
  clearing: Clearing,
) {
  const maps = mapsOf(clearing, useUi.getState().mapClearBoth);
  const names = maps.map((m) => m.map);
  const version = await inTurn(() => call(commands.devClearMaps(names)));
  put(undefined);
  names.forEach(dropDrawn);
  const open = roomOf(useChecks.getState().picked ?? "");
  if (open && names.includes(open.map) && open.part !== "a") closeCard();

  const label = labelOf(clearing.area, maps);
  const stays = staying(maps).map((s) => `${s.what}, ${s.why}`);
  const left = stays.length > 0 ? `. Stays: ${stays.join("; ")}` : "";
  offerUndo(panel, `Cleared ${label}${left}`, version);
}
