import type { Area, MapPart, MapShortcut } from "@/bindings";

/** `area`'s parts in `parts`: its maps first, the one at `age` leading,
 * then the other age's, each followed by its alternative, then its rooms
 * by number. */
export function partsOf(parts: MapPart[], area: Area, age: 0 | 1): MapPart[] {
  const order = [area.maps[age], area.maps[age === 0 ? 1 : 0]]
    .filter((m): m is string => m !== null)
    .flatMap((m) => [m, `${m}_Alternative`]);
  const rank = (p: MapPart) => order.indexOf(p.map);
  return parts
    .filter((p) => p.area === area.name)
    .sort(
      (a, b) =>
        Number(a.room !== null) - Number(b.room !== null) ||
        rank(a) - rank(b) ||
        (a.room ?? 0) - (b.room ?? 0),
    );
}

/** `area`'s shortcuts in `shortcuts`, in their order. */
export const shortcutsOf = (
  shortcuts: MapShortcut[] | undefined,
  area: Area,
): MapShortcut[] => (shortcuts ?? []).filter((s) => s.area === area.name);
