import { useEffect, useMemo } from "react";
import { MapSurface } from "@/features/map-view/map-surface";
import {
  addCorner,
  clearOutline,
  cutCorner,
  moveCorner,
  splitCorner,
  undoDraw,
} from "@/features/map-view/outline-draft";
import { usePanelStore } from "@/features/map-view/panel-store";
import type { RingActions } from "@/features/map-view/ring-handle";
import { RingHandles } from "@/features/map-view/ring-handles";
import { ringsPath } from "@/features/map-view/rooms-data";
import { closeRing } from "@/features/map-view/zone-save";
import type { Box } from "@/lib/map/levels";
import { typing } from "@/lib/typing";
import { useShell } from "@/stores/shell";

/** The draft on the map: the surface its corners are clicked on, its ring
 * and their handles, which go while it saves. Backspace undoes its last
 * change, as the undo keys do, and Escape drops it. Escape is taken before
 * an open card sees it, which would close too. Subscribes to whether it's
 * being saved. */
export function OutlineRing({ frame, r }: { frame: Box; r: number }) {
  const saving = useShell((s) => s.pages?.outline?.saving);

  useEffect(() => {
    if (saving) return;
    const key = (e: KeyboardEvent) => {
      if (typing(e)) return;
      if (e.key === "Backspace") {
        e.preventDefault();
        undoDraw();
      }
      if (e.key === "Escape") {
        e.stopPropagation();
        clearOutline();
      }
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, [saving]);

  return (
    <g>
      {!saving && (
        <MapSurface tool="outline" frame={frame} onPoint={addCorner} />
      )}
      <Ring r={r} />
      {!saving && <Handles r={r} />}
    </g>
  );
}

/** The ring through the corners, closed and filled once it's being saved.
 * Subscribes to both. */
function Ring({ r }: { r: number }) {
  const ring = useShell((s) => s.pages?.outline?.ring);
  const saving = useShell((s) => s.pages?.outline?.saving);

  if (!ring?.length) return null;

  // The path closes the ring, so one being drawn loses its "Z".
  const d = ringsPath([ring]);

  return (
    <path
      d={saving ? d : d.slice(0, -1)}
      fill="var(--color-focus)"
      fillOpacity={saving ? 0.18 : 0}
      stroke="var(--color-focus)"
      strokeWidth={r * 0.15}
      strokeLinejoin="round"
      className="pointer-events-none"
    />
  );
}

/** The ring's handles. Subscribes to it. */
function Handles({ r }: { r: number }) {
  const ring = useShell((s) => s.pages?.outline?.ring);

  const panel = usePanelStore();

  const actions = useMemo(
    (): RingActions => ({
      move: (_, i, p, first) => moveCorner(i, p, first),
      split: (_, i, p) => splitCorner(i, p),
      cut: (_, i) => cutCorner(i),
      close: () => void closeRing(panel),
    }),
    [panel],
  );

  return ring && <RingHandles rings={[ring]} open r={r} actions={actions} />;
}
