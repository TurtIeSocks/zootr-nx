import { useEffect } from "react";
import type { Area } from "@/bindings";
import { MapSurface } from "@/features/map-view/map-surface";
import { OnFloor } from "@/features/map-view/on-floor";
import { usePanelStore } from "@/features/map-view/panel-store";
import { Patch } from "@/features/map-view/patch";
import { RingLine } from "@/features/map-view/ring-line";
import { roomsWhere } from "@/features/map-view/rooms";
import { tint } from "@/features/map-view/rooms-data";
import {
  addPoint,
  closeSplit,
  halvesOf,
  readHalves,
  saveSplit,
} from "@/features/map-view/split-tool";
import { highOf, near, zoneFloor } from "@/features/map-view/view-3d";
import type { Box, Level } from "@/lib/map/levels";
import type { Corner } from "@/lib/map/rings";
import { toast } from "@/lib/toast";
import { typing } from "@/lib/typing";
import { useShell } from "@/stores/shell";

/** Props for {@link SplitLayer}. */
interface SplitLayerProps {
  area: Area | undefined;
  level: Level;
  frame: Box;
  r: number;
}

/** While a zone of the map shown is being split, the ground under the clicks
 * that put its line, the line and the two halves it makes. A change of map
 * drops it. */
export function SplitLayer({ area, level, frame, r }: SplitLayerProps) {
  const on = useShell((s) => s.pages?.split?.map);

  const map = roomsWhere(area, level, frame)?.map;

  // biome-ignore lint/correctness/useExhaustiveDependencies: The map says when.
  useEffect(() => closeSplit, [map]);

  if (!on || on !== map) return null;

  return (
    <g data-split>
      <Halves r={r} />
      <Line r={r} />
      <Surface frame={frame} />
    </g>
  );
}

/** The ground under its clicks. Enter or a double-click saves it, before a
 * button with the focus takes the key. */
function Surface({ frame }: { frame: Box }) {
  const panel = usePanelStore();

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Enter" || typing(e)) return;
      e.preventDefault();
      e.stopPropagation();
      if (!e.repeat) void saveSplit(panel);
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, [panel]);

  return (
    <MapSurface
      tool="split"
      frame={frame}
      onPoint={addPoint}
      onTwice={() => void saveSplit(panel)}
    />
  );
}

/** How far apart the line is put on the ground, in m. */
const STEP = 1;

/** `line` with a point each {@link STEP} between those clicked, so it follows
 * the ground. */
const laid = (line: Corner[]) =>
  line.flatMap((b, i): Corner[] => {
    const a = line[i - 1];
    if (!a) return [b];
    const n = Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1]) / STEP);
    const [ay, by] = [highOf(a), highOf(b)];
    return Array.from({ length: n }, (_, k) => {
      const t = (k + 1) / n;
      return [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        ay + (by - ay) * t,
      ];
    });
  });

/** The line, with a dot where each click put it. */
function Line({ r }: { r: number }) {
  const line = useShell((s) => s.pages?.split?.line);

  if (!line?.length) return null;

  return (
    <>
      <RingLine ring={laid(line)} open r={r} />
      {line.map((p, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: a point is its place in the line
        <OnFloor key={i} at={p} on={near(highOf(p))}>
          <circle
            data-split-point
            r={r * 0.4}
            fill="var(--color-focus)"
            className="pointer-events-none"
          />
        </OnFloor>
      ))}
    </>
  );
}

/** The two halves, read again as the line changes, each in a color of its
 * own: the bigger in the zone's. */
function Halves({ r }: { r: number }) {
  const line = useShell((s) => s.pages?.split?.line);
  const zone = useShell((s) => s.pages?.split?.zone);
  const halves = useShell((s) => halvesOf(s.pages?.split));

  // biome-ignore lint/correctness/useExhaustiveDependencies: The line says when.
  useEffect(() => {
    readHalves().catch(toast.error);
  }, [line]);

  if (!zone) return null;

  return halves.map(({ rings, heights }, i) => (
    <Patch
      // biome-ignore lint/suspicious/noArrayIndexKey: the bigger is first
      key={i}
      data-half={i}
      rings={rings}
      on={zoneFloor(heights, zone.height)}
      color={tint(zone.room, zone.part, i * 180)}
      fillOpacity={0.6}
      strokeWidth={r * 0.3}
    />
  ));
}
