import { useEffect, useMemo, useRef, useState } from "react";
import type { DoorRow, MapState, Pin, Row } from "@/bindings";
import { isDone, nameOf } from "@/checks/rows";
import { schemeUrl } from "@/lib/platform";
import { LevelTabs } from "@/map/level-tabs";
import {
  areaOf,
  type Box,
  frameOf,
  inside,
  isDungeon,
  type Level,
  levelFor,
  picturesOf,
  pinsIn,
  pinsOn,
  WORLD_SIZE,
  xz,
} from "@/map/levels";
import { Badge, CheckPin, LinkMark } from "@/map/pins";
import { useUi } from "@/stores/ui";

/** Props for {@link MapView}. */
interface MapViewProps {
  state: MapState;
  /** The rows the filter keeps: only theirs get pins. */
  rows: Row[];
  /** Every row, for the counts on badges. */
  all: Row[];
  doors: DoorRow[];
  level: Level;
  /** A level picked by hand. */
  onLevel: (level: Level) => void;
  picked: string | null;
  onPick: (row: Row) => void;
  /** Beside the tabs, at the bar's end. */
  extra?: React.ReactNode;
  /** Over the map's top right corner. */
  overlay?: React.ReactNode;
  /** Where to draw Link and which way he faces, when the level shows him. */
  link?: { x: number; z: number; yaw: number } | null;
  /** Follow is following: the map pans to keep Link in view. */
  following?: boolean;
  /** The map dragged or zoomed by hand. */
  onMove?: () => void;
  /** Dungeons, by map, drawn without their floors: no map found yet. */
  hidden?: string[];
}

/** The map: the level's pictures with its pins, doors and badges, and the
 * tabs that pick a level. */
export function MapView(props: MapViewProps) {
  const { state, level, onLevel, extra } = props;
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-wrap items-center gap-2 border-line border-b px-3 py-2">
        <LevelTabs state={state} level={level} onLevel={onLevel} />
        {extra && (
          <span className="ml-auto flex items-center gap-2">{extra}</span>
        )}
      </div>
      <div className="relative flex min-h-0 flex-1 flex-col">
        <Drawing {...props} />
        {props.overlay && (
          <div className="absolute top-2 right-2 flex flex-col gap-1">
            {props.overlay}
          </div>
        )}
      </div>
    </div>
  );
}

/** The level as an SVG over its pictures: wheel to zoom about the pointer,
 * drag to pan, double-click to see it whole. */
function Drawing({
  state,
  rows,
  all,
  doors,
  level,
  onLevel,
  picked,
  onPick,
  link,
  following,
  onMove,
  hidden,
}: MapViewProps) {
  const [arrow] = useUi.usePath("linkArrow");
  const frame = useMemo(() => frameOf(state, level), [state, level]);
  const whole = useMemo((): Box => frame ?? [0, 0, 1, 1], [frame]);
  const { box, setBox, svg, handlers } = useZoom(whole, onMove);
  const { x: lx, z: lz } = link ?? {};
  useEffect(() => {
    // Off the picture there's nothing to see round him.
    if (!following || lx === undefined || lz === undefined) return;
    if (!inside(whole, lx, lz)) return;
    setBox((b) =>
      near(b, lx, lz) ? b : [lx - b[2] / 2, lz - b[3] / 2, b[2], b[3]],
    );
  }, [following, lx, lz, whole, setBox]);
  const [missing, setMissing] = useState<string[]>([]);
  const area = areaOf(state, level);
  const unmapped = !!area?.maps[0] && !!hidden?.includes(area.maps[0]);
  const pictures = unmapped ? [] : picturesOf(state, level);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new level tries its pictures afresh
  useEffect(() => setMissing([]), [level]);
  const r = box[2] / 110;
  const byHash = useMemo(
    () => new Map(rows.map((r) => [r.spot.hash, r])),
    [rows],
  );
  const allByHash = useMemo(
    () => new Map(all.map((r) => [r.spot.hash, r])),
    [all],
  );
  const rowsOf = (pins: Pin[], from = byHash) =>
    pins.flatMap((p) => from.get(p.hash) ?? []);
  if (!frame) {
    return (
      <p className="p-6 text-center text-ink-muted text-sm">
        No map art for this area
      </p>
    );
  }
  return (
    <div className="relative min-h-0 flex-1">
      {(unmapped ||
        area?.plan ||
        (missing.length > 0 && missing.length === pictures.length)) && (
        <p className="absolute top-2 left-3 text-ink-muted text-xs">
          {unmapped
            ? "Map not found yet"
            : area?.plan
              ? "No map art: its floor plan"
              : "No map art"}
        </p>
      )}
      <svg
        ref={svg}
        role="img"
        aria-label={area ? `Map of ${area.label}` : "World map"}
        viewBox={box.join(" ")}
        className="size-full cursor-grab touch-none select-none active:cursor-grabbing"
        {...handlers}
      >
        {pictures.map((name) => (
          <image
            key={name}
            href={schemeUrl("zootr-map", `${name}.png`)}
            x={frame[0]}
            y={frame[1]}
            width={frame[2]}
            height={frame[3]}
            preserveAspectRatio="none"
            onError={() => setMissing((m) => [...m, name])}
          />
        ))}
        {!area &&
          state.areas.map((a) => {
            const shown = rowsOf(pinsIn(state, a), allByHash);
            if (!a.world || shown.length === 0) return null;
            const [u, v] = a.world;
            return (
              <Badge
                key={a.name}
                rows={shown}
                x={(u ?? 0) * WORLD_SIZE[0]}
                z={(v ?? 0) * WORLD_SIZE[1]}
                r={r * 1.6}
                text={String(shown.filter((r) => !isDone(r)).length)}
                label={a.label}
                onOpen={() => onLevel(levelFor(state, a, level.age))}
              />
            );
          })}
        {area &&
          !isDungeon(area) &&
          state.doors
            .filter(
              (d) => d.map === area.maps[level.age] && inside(frame, ...xz(d)),
            )
            .map((d) => {
              const row = doors.find((r) => r.id === d.id);
              const behind = row ? row.found : d.id;
              const dungeon = state.doors.find((x) => x.id === behind);
              const target = state.areas.find(
                (a) => a.maps[0] === dungeon?.dungeon,
              );
              const shown = dungeon
                ? rowsOf(
                    state.pins.filter((p) => p.map === dungeon.dungeon),
                    allByHash,
                  )
                : [];
              const [x, z] = xz(d);
              return (
                <Badge
                  key={d.id}
                  rows={shown}
                  x={x}
                  z={z}
                  r={r * 1.4}
                  text={
                    dungeon
                      ? String(shown.filter((r) => !isDone(r)).length)
                      : "?"
                  }
                  label={
                    dungeon ? dungeon.label : `${d.label} door, not yet seen`
                  }
                  onOpen={
                    target
                      ? () => onLevel(levelFor(state, target, level.age))
                      : undefined
                  }
                />
              );
            })}
        {pinsOn(state, level).map((p) => {
          const row = byHash.get(p.hash);
          if (!row) return null;
          const [x, z] = xz(p);
          return (
            <CheckPin
              key={`${p.map}-${p.hash}`}
              row={row}
              x={x}
              z={z}
              r={r * 0.55}
              picked={picked === p.hash}
              onPick={onPick}
            />
          );
        })}
        {link && (
          <LinkMark
            x={link.x}
            z={link.z}
            yaw={link.yaw}
            r={r * (area ? 1.8 : 2.4)}
            color={arrow}
          />
        )}
      </svg>
    </div>
  );
}

/** Whether `(x, z)` lies well inside `box`, a tenth of it from each edge. */
function near([left, top, w, d]: Box, x: number, z: number) {
  return inside([left + w / 10, top + d / 10, w * 0.8, d * 0.8], x, z);
}

/** Wheel zoom about the pointer, drag to pan and double-click to reset,
 * over `whole`, telling `onMove` of each. A press that doesn't move still
 * clicks what's under it. */
function useZoom(whole: Box, onMove?: () => void) {
  const [box, setBox] = useState<Box>(whole);
  useEffect(() => setBox(whole), [whole]);
  const svg = useRef<SVGSVGElement>(null);
  const drag = useRef<{ x: number; y: number; moved: boolean } | null>(null);
  const toWorld = (cx: number, cy: number) => {
    const m = svg.current?.getScreenCTM()?.inverse();
    if (!m) return null;
    const p = new DOMPoint(cx, cy).matrixTransform(m);
    return [p.x, p.y] as const;
  };
  useEffect(() => {
    const el = svg.current;
    if (!el) return;
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      const at = toWorld(e.clientX, e.clientY);
      if (!at) return;
      onMove?.();
      const k = Math.exp(e.deltaY * 0.0015);
      setBox(([x, z, w, d]) => {
        const nw = Math.min(Math.max(w * k, whole[2] / 40), whole[2] * 2);
        const s = nw / w;
        return [at[0] - (at[0] - x) * s, at[1] - (at[1] - z) * s, nw, d * s];
      });
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => el.removeEventListener("wheel", wheel);
  });
  const handlers = {
    onPointerDown: (e: React.PointerEvent) => {
      drag.current = { x: e.clientX, y: e.clientY, moved: false };
    },
    onPointerMove: (e: React.PointerEvent<SVGSVGElement>) => {
      const d = drag.current;
      if (!d) return;
      const a = toWorld(d.x, d.y);
      const b = toWorld(e.clientX, e.clientY);
      if (!a || !b) return;
      if (!d.moved && Math.hypot(e.clientX - d.x, e.clientY - d.y) > 3) {
        // Captured only once it's a drag, so a press on a pin still clicks it.
        d.moved = true;
        e.currentTarget.setPointerCapture(e.pointerId);
        onMove?.();
      }
      if (!d.moved) return;
      setBox(([x, z, w, h]) => [x - (b[0] - a[0]), z - (b[1] - a[1]), w, h]);
      drag.current = { ...d, x: e.clientX, y: e.clientY };
    },
    onPointerUp: () => {
      drag.current = null;
    },
    onDoubleClick: () => {
      onMove?.();
      setBox(whole);
    },
  };
  return { box, setBox, svg, handlers };
}

/** Props for {@link OffMap}. */
interface OffMapProps {
  rows: Row[];
  picked: string | null;
  onPick: (row: Row) => void;
}

/** The checks no map shows: gifts, shop flows, maps with no picture. */
export function OffMap({ rows, picked, onPick }: OffMapProps) {
  return (
    <section className="flex min-h-0 w-60 flex-col border-line border-l">
      <h2 className="border-line border-b px-3 py-2 font-medium text-ink-muted text-xs">
        Not on the map ({rows.length})
      </h2>
      <ul className="min-h-0 flex-1 overflow-auto text-[13px]">
        {rows.map((r) => (
          <li key={r.spot.hash}>
            <button
              type="button"
              aria-pressed={picked === r.spot.hash}
              className="w-full truncate px-3 py-1 text-left hover:bg-hover aria-pressed:bg-hover"
              onClick={() => onPick(r)}
            >
              {nameOf(r)}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
