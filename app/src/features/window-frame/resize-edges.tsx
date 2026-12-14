import { getCurrentWindow } from "@tauri-apps/api/window";
import type { PointerEvent } from "react";
import type { Edge } from "@/bindings";
import { useUi } from "@/stores/ui";

type Direction = Parameters<
  ReturnType<typeof getCurrentWindow>["startResizeDragging"]
>[0];

/** An edge's place and cursor, or a corner's, which shows a grip. */
const EDGE = "absolute z-50";
const CORNER = `${EDGE} size-3 rounded-full bg-primary`;

/** Each edge and corner by the way it drags. */
const EDGES: [Direction, string][] = [
  ["North", `${EDGE} inset-x-3 top-0 h-1.5 cursor-ns-resize`],
  ["South", `${EDGE} inset-x-3 bottom-0 h-1.5 cursor-ns-resize`],
  ["West", `${EDGE} inset-y-3 left-0 w-1.5 cursor-ew-resize`],
  ["East", `${EDGE} inset-y-3 right-0 w-1.5 cursor-ew-resize`],
  ["NorthWest", `${CORNER} top-0 left-0 cursor-nwse-resize`],
  ["NorthEast", `${CORNER} top-0 right-0 cursor-nesw-resize`],
  ["SouthWest", `${CORNER} bottom-0 left-0 cursor-nesw-resize`],
  ["SouthEast", `${CORNER} right-0 bottom-0 cursor-nwse-resize`],
];

/** Where the bar marking a stuck edge sits, across then down. */
const STUCK: Record<"x" | "y", Record<Edge, string>> = {
  x: { start: "inset-y-0 left-0 w-1", end: "inset-y-0 right-0 w-1" },
  y: { start: "inset-x-0 top-0 h-1", end: "inset-x-0 bottom-0 h-1" },
};

/** The edges and corners an overlay resizes by while it's arranged, drawn
 * so it shows that it can be, and a bar on each edge of the game's
 * picture it's stuck to. */
export function ResizeEdges() {
  const snapX = useUi((s) => s.pop.on?.snap_x);
  const snapY = useUi((s) => s.pop.on?.snap_y);

  const stuck = [snapX && STUCK.x[snapX], snapY && STUCK.y[snapY]].filter(
    (at): at is string => !!at,
  );
  const drag = (to: Direction) => (e: PointerEvent) => {
    if (e.button !== 0) return;
    e.preventDefault();
    void getCurrentWindow().startResizeDragging(to);
  };

  return (
    <>
      <div className="pointer-events-none absolute inset-0 z-50 rounded-sm border-2 border-primary/70 border-dashed" />
      {stuck.map((at) => (
        <div
          key={at}
          data-stuck
          className={`pointer-events-none absolute z-50 bg-primary ${at}`}
        />
      ))}
      {EDGES.map(([to, className]) => (
        <div
          key={to}
          aria-hidden
          data-edge={to}
          className={className}
          onPointerDown={drag(to)}
        />
      ))}
    </>
  );
}
