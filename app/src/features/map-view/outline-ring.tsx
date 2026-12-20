import { useEffect } from "react";
import { OutlineCorner } from "@/features/map-view/outline-corner";
import {
  addCorner,
  clearOutline,
  dropCorner,
} from "@/features/map-view/outline-draft";
import { toWorld } from "@/features/map-view/use-zoom";
import type { Box } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

/** Whether a key press belongs to a field, not the map. */
const typing = (e: KeyboardEvent) =>
  e.target instanceof HTMLElement &&
  (e.target.isContentEditable ||
    ["INPUT", "TEXTAREA", "SELECT"].includes(e.target.tagName));

/** The draft on the map: the surface its corners are clicked on, its
 * ring and its corners. Backspace drops the last corner and Escape the
 * draft. Escape is taken before the room's card sees it, which would
 * close too. */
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
    <g data-outline-draft>
      <Surface frame={frame} />
      <Ring r={r} />
      <Corners r={r} />
    </g>
  );
}

/** While the ring is open, the map under a click that adds a corner: a
 * double-click's second click takes it back, as the double-click resets
 * the view. Subscribes to whether it's closed. */
function Surface({ frame }: { frame: Box }) {
  const closed = useShell((s) => s.pages?.outline?.closed);

  if (closed) return null;

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the map's surface, where a click puts a corner
    <rect
      data-outline-surface
      x={frame[0]}
      y={frame[1]}
      width={frame[2]}
      height={frame[3]}
      fill="transparent"
      className="pointer-events-auto cursor-crosshair"
      onClick={(e) => {
        if (e.detail > 1) return dropCorner();
        const p = toWorld(
          e.currentTarget.ownerSVGElement,
          e.clientX,
          e.clientY,
        );
        if (p) addCorner([p[0], p[1]]);
      }}
    />
  );
}

/** The ring through the corners, filled once closed. Subscribes to the
 * corners and whether it's closed. */
function Ring({ r }: { r: number }) {
  const points = useShell((s) => s.pages?.outline?.points);
  const closed = useShell((s) => s.pages?.outline?.closed);

  const d = points?.length
    ? `M${points.map(([x, z]) => `${x} ${z}`).join("L")}${closed ? "Z" : ""}`
    : "";

  return (
    <path
      d={d}
      fill="var(--color-focus)"
      fillOpacity={closed ? 0.18 : 0}
      stroke="var(--color-focus)"
      strokeWidth={r * 0.15}
      strokeLinejoin="round"
      className="pointer-events-none"
    />
  );
}

/** A handle on each corner. Subscribes to how many there are. */
function Corners({ r }: { r: number }) {
  const points = useShell((s) => s.pages?.outline?.points);

  if (!points) return null;

  return points.map((_, i) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: a corner is its place in the ring
    <OutlineCorner key={i} i={i} r={r} />
  ));
}
