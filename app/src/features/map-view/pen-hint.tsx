import { GLASS } from "@/features/map-view/glass";
import { closePen } from "@/features/map-view/outline-draft";
import { usePanel } from "@/features/map-view/panel-store";
import { usePutAway } from "@/features/map-view/use-put-away";
import { cn } from "@/lib/utils";
import { useShell } from "@/stores/shell";

/** How to start a zone, at the map's foot while the pen is out in dev mode:
 * a card would lie over the rooms it asks a click on. The room's card says
 * the rest, from the first corner on. */
export function PenHint() {
  const on = useShell((s) => s.pages?.pen);

  const dev = usePanel((s) => s.dev.on);

  if (!on || !dev) return null;

  return <Hint />;
}

/** The hint, which Escape puts away with the pen. */
function Hint() {
  usePutAway(closePen);

  return (
    <p
      role="status"
      className={cn(
        GLASS,
        "whitespace-nowrap rounded-full px-3 py-1 text-ink text-xs",
      )}
    >
      Click in a room for the zone's first corner. Escape stops.
    </p>
  );
}
