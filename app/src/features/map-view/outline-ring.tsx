import { useEffect } from "react";
import { MapSurface } from "@/features/map-view/map-surface";
import { OutlineCorner } from "@/features/map-view/outline-corner";
import {
  addCorner,
  clearOutline,
  dropCorner,
} from "@/features/map-view/outline-draft";
import { ringsPath } from "@/features/map-view/rooms-data";
import type { Box } from "@/lib/map/levels";
import { typing } from "@/lib/typing";
import { useShell } from "@/stores/shell";

/** The draft on the map: the surface its corners are clicked on, its
 * rings and their corners. Backspace drops the last corner and Escape the
 * draft. Escape is taken before an open card sees it, which would close
 * too. */
export function OutlineRing({ frame, r }: { frame: Box; r: number }) {
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (typing(e)) return;
      if (e.key === "Backspace") {
        e.preventDefault();
        dropCorner();
      }
      if (e.key === "Escape") {
        e.stopPropagation();
        clearOutline();
      }
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, []);

  return (
    <g>
      <Surface frame={frame} />
      <Ring r={r} />
      <Corners r={r} />
    </g>
  );
}

/** While the ring is open, the map under a click that adds a corner.
 * Subscribes to whether it's closed. */
function Surface({ frame }: { frame: Box }) {
  const closed = useShell((s) => s.pages?.outline?.closed);

  if (closed) return null;

  return (
    <MapSurface
      tool="outline"
      frame={frame}
      onPoint={addCorner}
      onTwice={dropCorner}
    />
  );
}

/** The rings through the corners, filled once closed. Subscribes to the
 * corners and whether they're closed. */
function Ring({ r }: { r: number }) {
  const rings = useShell((s) => s.pages?.outline?.rings);
  const closed = useShell((s) => s.pages?.outline?.closed);

  // The path closes each ring, so the one being drawn loses its last "Z".
  const d = ringsPath(rings ?? []);

  return (
    <path
      d={closed ? d : d.slice(0, -1)}
      fill="var(--color-focus)"
      fillOpacity={closed ? 0.18 : 0}
      fillRule="evenodd"
      stroke="var(--color-focus)"
      strokeWidth={r * 0.15}
      strokeLinejoin="round"
      className="pointer-events-none"
    />
  );
}

/** A handle on each corner of each ring. Subscribes to the rings. */
function Corners({ r }: { r: number }) {
  const rings = useShell((s) => s.pages?.outline?.rings);

  return rings?.flatMap((ring, k) =>
    ring.map((_, i) => (
      // biome-ignore lint/suspicious/noArrayIndexKey: a corner is its place in its ring
      <OutlineCorner key={`${k}:${i}`} ring={k} i={i} r={r} />
    )),
  );
}
