import { FootHint } from "@/features/map-view/foot-hint";
import { closePen } from "@/features/map-view/outline-draft";
import { usePanel } from "@/features/map-view/panel-store";
import { floorOf } from "@/features/map-view/rooms-data";
import { useShell } from "@/stores/shell";

/** How to start a zone, at the map's foot while the pen is out in dev mode.
 * The room's card says the rest, from the first corner on. */
export function PenHint() {
  const on = useShell((s) => s.pages?.pen);

  const dev = usePanel((s) => s.dev.on);
  const rooms = usePanel((s) => floorOf(s) !== null);

  if (!on || !dev) return null;

  return (
    <FootHint onEscape={closePen}>
      {rooms
        ? "Click in a room for the zone's first corner."
        : "Click the map for the zone's first corner."}
    </FootHint>
  );
}
