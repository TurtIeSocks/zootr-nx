import { usePanel } from "@/features/map-view/panel-store";
import { useSelectedChecks } from "@/features/map-view/selection-card/use-selected-checks";

/** Says how many selected checks no room file of this map holds, which
 * the card leaves out. */
export function LeftOut() {
  const count = usePanel((s) => s.selected.size);

  const checks = useSelectedChecks();

  const left = count - new Set(checks.map((c) => c.hash)).size;

  if (left === 0) return null;

  return (
    <p className="mt-1 text-ink-faint text-xs">
      {left} in no room file of this map: left out.
    </p>
  );
}
