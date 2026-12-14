import { SHOWN } from "@/features/map-view/summed-shown";
import { useShell } from "@/stores/shell";

/** That the search keeps only so many sets a step, said once all of what it
 * found show. Subscribes to whether all show. */
export function SummedCapped({ count }: { count: number }) {
  const all = useShell((s) => s.pages?.summedUp?.all ?? false);

  if (!all && count > SHOWN) return null;

  return (
    <p className="mt-0.5 text-ink-muted text-xs">
      The search keeps {count} sets a step: there may be more.
    </p>
  );
}
