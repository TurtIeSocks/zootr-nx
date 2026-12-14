import type { RunRow } from "@/bindings";
import { BuildOverview } from "@/features/generate";
import { useShell } from "@/stores/shell";

/** The locked settings, read in place once View is on. Subscribes to
 * whether they show. */
export function LockedOverview({ row }: { row: RunRow }) {
  const open = useShell((s) => s.play?.play?.locked?.open ?? false);

  if (!open) return null;

  return (
    <div className="border-line border-t p-4">
      <BuildOverview row={row} spot="locked" />
    </div>
  );
}
