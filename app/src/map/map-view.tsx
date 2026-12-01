import { ArrowLeft, Minus, Plus } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { Area, DoorRow, MapState, Pin, Row, Stone } from "@/bindings";
import { isDone } from "@/checks/rows";
import { stoneKey } from "@/checks/stones";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { schemeUrl } from "@/lib/platform";
import { cn } from "@/lib/utils";
import { AreaSearch } from "@/map/area-search";
import { fanOut } from "@/map/fan";
import { GLASS } from "@/map/glass";
import { AgePicker, FloorPicker } from "@/map/level-picker";
import {
  areaOf,
  type Box,
  exitsOn,
  frameOf,
  inside,
  isDungeon,
  type Level,
  levelFor,
  picturesOf,
  pinsAt,
  pinsOn,
  stonesOn,
  WORLD,
  WORLD_SIZE,
  xz,
} from "@/map/levels";
import { Badge, CheckPin, ExitMark, LinkMark, StoneMark } from "@/map/pins";
import { useBack } from "@/map/use-back";
import { useUi } from "@/stores/ui";

/** Why Show hides `area`: its map not found yet, or not visited yet. */
const unseenNote = (area: Area) =>
  isDungeon(area) ? "map not found yet" : "not visited yet";

const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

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
  /** The pointer or focus came onto a pin, or left it. */
  onHover?: (row: Row | null) => void;
  /** The seed's gossip stones, pinned where they stand. */
  stones?: Stone[];
  onPickStone?: (stone: Stone) => void;
  onHoverStone?: (stone: Stone | null) => void;
  /** Stacked over the map's top right corner. */
  corner?: React.ReactNode;
  /** Over the bottom right corner, above the zoom buttons. */
  follow?: React.ReactNode;
  /** Where to draw Link and which way he faces, when the level shows him. */
  link?: { x: number; z: number; yaw: number } | null;
  /** Follow is following: the map pans to keep Link in view. */
  following?: boolean;
  /** The map dragged or zoomed by hand. */
  onMove?: () => void;
  /** Areas, by name, drawn without their pictures: the pause map would
   * leave them out. */
  hidden?: Set<string>;
  /** Draws what each done check gave whatever the map's setting says. */
  art?: boolean;
}

/** The level as an SVG over its pictures, its controls over its corners:
 * wheel to zoom about the pointer, drag to pan, double-click to see it
 * whole. */
export function MapView({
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
  art,
  corner,
  follow,
  onHover,
  stones = [],
  onPickStone,
  onHoverStone,
}: MapViewProps) {
  const [arrow] = useUi.usePath("linkArrow");
  const frame = useMemo(() => frameOf(state, level), [state, level]);
  const whole = useMemo((): Box => frame ?? [0, 0, 1, 1], [frame]);
  const { box, setBox, svg, handlers, zoom } = useZoom(whole, onMove);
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
  const { age } = level;
  const back = useMemo(
    () => (area ? () => onLevel({ ...WORLD, age }) : undefined),
    [area, age, onLevel],
  );
  useBack(back);
  const unseen = !!area && !!hidden?.has(area.name);
  const pictures = unseen ? [] : picturesOf(state, level);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new level tries its pictures afresh
  useEffect(() => setMissing([]), [level]);
  const r = box[2] / 110;
  const byHash = useMemo(
    () => new Map(rows.map((r) => [r.spot.hash, r])),
    [rows],
  );
  // Only the pins drawn push each other aside.
  const shown = pinsOn(state, level).filter((p) => byHash.has(p.hash));
  const spread = fanOut(
    shown.map((p) => {
      const [x, z] = xz(p);
      return { hash: p.hash, x, z };
    }),
    r,
  );
  const allByHash = useMemo(
    () => new Map(all.map((r) => [r.spot.hash, r])),
    [all],
  );
  const rowsOf = (pins: Pin[], from = byHash) =>
    pins.flatMap((p) => from.get(p.hash) ?? []);
  const note = !frame
    ? "No map art for this area"
    : unseen && area
      ? capital(unseenNote(area))
      : area?.plan
        ? "No map art: its floor plan"
        : missing.length > 0 && missing.length === pictures.length
          ? "No map art"
          : null;
  return (
    <div className="relative min-h-0 flex-1 overflow-hidden">
      {frame && (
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
              if (!a.world) return null;
              // An area Show hides keeps its badge, but not its count.
              const unseen = !!hidden?.has(a.name);
              const shown = unseen
                ? []
                : rowsOf(pinsAt(state, a, level.age), allByHash);
              if (!unseen && shown.length === 0) return null;
              const [u, v] = a.world;
              return (
                <Badge
                  key={a.name}
                  rows={shown}
                  x={(u ?? 0) * WORLD_SIZE[0]}
                  z={(v ?? 0) * WORLD_SIZE[1]}
                  r={r * 1.6}
                  text={
                    unseen
                      ? "?"
                      : String(shown.filter((r) => !isDone(r)).length)
                  }
                  label={unseen ? `${a.label}, ${unseenNote(a)}` : a.label}
                  onOpen={() => onLevel(levelFor(state, a, level.age))}
                />
              );
            })}
          {area &&
            !isDungeon(area) &&
            state.doors
              .filter(
                (d) =>
                  d.map === area.maps[level.age] && inside(frame, ...xz(d)),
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
                    key={`${d.id}-${d.map}`}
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
                        ? () =>
                            onLevel(levelFor(state, target, level.age, area))
                        : undefined
                    }
                  />
                );
              })}
          {frame &&
            exitsOn(state, level).map(({ link, to }) => {
              const [x, z] = xz(link);
              // Out is away from the picture's middle.
              const out = Math.atan2(
                z - (frame[1] + frame[3] / 2),
                x - (frame[0] + frame[2] / 2),
              );
              return (
                <ExitMark
                  key={`${link.to}-${x}-${z}`}
                  x={x}
                  z={z}
                  r={r * 0.9}
                  out={out}
                  label={to.label}
                  onOpen={() =>
                    onLevel(levelFor(state, to, level.age, area ?? undefined))
                  }
                />
              );
            })}
          {stonesOn(state, level).map((p) => {
            const stone = stones.find((s) => s.name === p.name);
            if (!stone) return null;
            const [x, z] = xz(p);
            return (
              <StoneMark
                key={`${p.map}-${p.name}`}
                stone={stone}
                x={x}
                z={z}
                r={r * 0.8}
                picked={picked === stoneKey(stone.name)}
                onPick={(s) => onPickStone?.(s)}
                onHover={onHoverStone}
              />
            );
          })}
          {shown.map((p) => {
            const row = byHash.get(p.hash);
            if (!row) return null;
            const [x, z] = spread.get(p.hash) ?? xz(p);
            return (
              <CheckPin
                key={`${p.map}-${p.hash}`}
                row={row}
                x={x}
                z={z}
                r={r}
                picked={picked === p.hash}
                onPick={onPick}
                onHover={onHover}
                art={art}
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
      )}
      <AreaSearch state={state} level={level} onLevel={onLevel} />
      <Corner className="top-3 left-3">
        <Tip tip="World map" side="right">
          <Button
            size="icon-sm"
            variant="secondary"
            className="shadow-md"
            aria-label="Back to the world map"
            disabled={!back}
            onClick={back}
          >
            <ArrowLeft />
          </Button>
        </Tip>
      </Corner>
      {corner && <Corner className="top-3 right-3">{corner}</Corner>}
      <Corner className="top-1/2 left-3 -translate-y-1/2">
        <FloorPicker state={state} level={level} onLevel={onLevel} />
      </Corner>
      <Corner className="bottom-3 left-3">
        <AgePicker state={state} level={level} onLevel={onLevel} />
      </Corner>
      <Corner className="right-3 bottom-3">
        {follow}
        {frame && (
          <>
            <Tip tip="Zoom in" side="left">
              <Button
                size="icon-sm"
                variant="secondary"
                className="shadow-md"
                aria-label="Zoom in"
                onClick={() => zoom(1 / STEP)}
              >
                <Plus />
              </Button>
            </Tip>
            <Tip tip="Zoom out" side="left">
              <Button
                size="icon-sm"
                variant="secondary"
                className="shadow-md"
                aria-label="Zoom out"
                onClick={() => zoom(STEP)}
              >
                <Minus />
              </Button>
            </Tip>
          </>
        )}
      </Corner>
      {note && (
        <p
          className={cn(
            GLASS,
            "absolute bottom-4 left-1/2 -translate-x-1/2 rounded-full px-3 py-1 text-ink-muted text-xs",
          )}
        >
          {note}
        </p>
      )}
    </div>
  );
}

/** How far one zoom button press zooms. */
const STEP = 1.5;

/** A stack of controls over one of the map's corners. */
function Corner({
  className,
  children,
}: {
  className: string;
  children: React.ReactNode;
}) {
  return (
    <div className={cn("absolute z-10 flex flex-col gap-1", className)}>
      {children}
    </div>
  );
}

/** `children` with `tip` beside it on hover. */
function Tip({
  tip,
  side,
  children,
}: {
  tip: string;
  side: "left" | "right";
  children: React.ReactNode;
}) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>{children}</TooltipTrigger>
      <TooltipContent side={side}>{tip}</TooltipContent>
    </Tooltip>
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
  /** Zooms by `k` about `at`, within 40 times in and twice out. */
  const scale = (k: number, at?: readonly [number, number]) =>
    setBox(([x, z, w, d]) => {
      const [ax, az] = at ?? [x + w / 2, z + d / 2];
      const nw = Math.min(Math.max(w * k, whole[2] / 40), whole[2] * 2);
      const s = nw / w;
      return [ax - (ax - x) * s, az - (az - z) * s, nw, d * s];
    });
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
      scale(Math.exp(e.deltaY * 0.0015), at);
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
  // The buttons zoom about the middle, which keeps Link there while
  // following, so they don't stop it as the wheel does.
  return { box, setBox, svg, handlers, zoom: (k: number) => scale(k) };
}
