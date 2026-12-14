import { GhostButton } from "@/components/buttons/ghost";
import { SHOWN } from "@/features/map-view/summed-shown";
import { useShell } from "@/stores/shell";

/** Show all the sets, or fewer, once there are more than show. Subscribes to
 * whether all show. */
export function SummedToggle({ count }: { count: number }) {
  const all = useShell((s) => s.pages?.summedUp?.all ?? false);

  if (count <= SHOWN) return null;

  return (
    <GhostButton
      className="mt-0.5 -ml-2"
      onClick={() => useShell.setPath("pages.summedUp.all", !all)}
    >
      {all ? "Show fewer" : `Show all ${count}`}
    </GhostButton>
  );
}
