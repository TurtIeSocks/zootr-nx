import { create } from "zustand";
import type { DoorRow, Near, Nearby } from "@/bindings";
import { type Area, isDone } from "@/lib/checks/rows";

/** How the list orders its areas: by name, or nearest Link first. */
export const SORTS = [
  { id: "area", label: "Area" },
  { id: "near", label: "Nearest" },
] as const;

/** A sort's id. */
export type Sort = (typeof SORTS)[number]["id"];

/** How far Link goes, in metres, before Nearest sorts again. */
export const STIR = 8;

/** Nearest's answer the list sorts by: null while Nearest isn't showing,
 * or no answer has come yet. */
export const useNearby = create<{ nearby: Nearby | null }>(() => ({
  nearby: null,
}));

/** Whether Link has gone far enough from `was` to sort again: to another
 * map, or {@link STIR} metres. */
export function stirred(was: Nearby | null, now: Nearby): boolean {
  if (!was || was.map !== now.map) return true;
  const [x, y, z] = now.at.map((c, i) => (c ?? 0) - (was.at[i] ?? 0));
  return Math.hypot(x ?? 0, y ?? 0, z ?? 0) >= STIR;
}

/** A check's distance, as a row shows it: metres in Link's map, else the
 * doors on the way. */
export const nearText = (near: Near): string =>
  near.doors === 0
    ? `${Math.round(near.metres ?? 0)} m`
    : `${near.doors} ${near.doors === 1 ? "door" : "doors"}`;

/** The doors as the command takes them: only what Link found behind each,
 * never what the seed put there. */
export const ways = (doors: DoorRow[]) =>
  doors.map((d) => ({ id: d.id, kind: d.kind, found: d.found }));

/** `areas` nearest first: each area by its nearest check not done, each
 * area's rows by distance. Rows with no distance (no spot, or no way
 * there Link knows) go last by name, as do areas with none. */
export function byNearest(
  areas: Area[],
  checks: Partial<Record<string, Near>>,
): Area[] {
  const far = (hash: string) => checks[hash]?.metres ?? Infinity;
  const nearest = (a: Area) =>
    Math.min(
      Infinity,
      ...a.rows.filter((r) => !isDone(r)).map((r) => far(r.spot.hash)),
    );
  // A stable sort keeps the name order between equals.
  return areas
    .map((a) => ({
      ...a,
      rows: [...a.rows].sort(
        (p, q) => far(p.spot.hash) - far(q.spot.hash) || 0,
      ),
    }))
    .map((a) => ({ a, n: nearest(a) }))
    .sort((p, q) => (p.n === q.n ? 0 : p.n - q.n))
    .map(({ a }) => a);
}
