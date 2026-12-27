import type { DevRoom } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { clearOutline } from "@/features/map-view/outline-draft";
import { ALT, MOD } from "@/lib/platform";
import { useShell } from "@/stores/shell";

/** The outline being drawn for this card's zone, or for a new zone of this
 * room (hand-owned places spec, C4): how to draw it, and a way out.
 * Subscribes to whose outline it is. */
export function OutlineBar({ room }: { room: DevRoom }) {
  const leaf = useShell((s) => s.pages?.outline?.leaf);
  const zone = useShell((s) => s.pages?.outline?.zone);

  const here = zone === room.part || (zone === null && room.part === "a");

  if (leaf !== room.leaf || !here) return null;

  return (
    <section
      aria-label="Outline"
      className="mt-2 rounded border border-line p-2 text-xs"
    >
      <p className="mb-1.5 text-ink-faint">
        Click the map for each corner, then the first to close and save it.
        Right-click deletes a corner, {MOD}Z undoes, Escape stops. Hold {ALT} to
        stop it snapping to other zones.
      </p>
      <GhostButton className="mt-1" onClick={clearOutline}>
        Cancel
      </GhostButton>
    </section>
  );
}
