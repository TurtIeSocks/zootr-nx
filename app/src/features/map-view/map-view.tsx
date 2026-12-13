import { ArrowLeft, Minus, Moon, Plus, Sun } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import type { Area, DoorRow, MapState, Pin, Row, Stone } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { AreaSearch } from "@/features/map-view/area-search";
import { AreaWarps, RoomWarps } from "@/features/map-view/area-warp";
import { fanOut } from "@/features/map-view/fan";
import { FollowedLink } from "@/features/map-view/follow-controls";
import { GLASS } from "@/features/map-view/glass";
import { placeOf } from "@/features/map-view/grottos";
import { AgePicker, FloorPicker } from "@/features/map-view/level-picker";
import { usePanel } from "@/features/map-view/panel-store";
import { Badge, CheckPin, ExitMark, StoneMark } from "@/features/map-view/pins";
import { useBack } from "@/features/map-view/use-back";
import { useClock } from "@/features/map-view/use-clock";
import { useZoom } from "@/features/map-view/use-zoom";
import { isCounted, isDone } from "@/lib/checks/rows";
import { stoneKey } from "@/lib/checks/stones";
import { hhmm, isDay } from "@/lib/clock";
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
} from "@/lib/map/levels";
import { schemeUrl } from "@/lib/platform";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui";

/** Why Show hides `area`: its map not found yet, or not visited yet. */
const unseenNote = (area: Area) =>
  isDungeon(area) ? "map not found yet" : "not visited yet";

const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** A stone's pick where the map offers none. */
const NONE = () => {};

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
  /** Shows the age picker. Off where the age is always Link's. */
  ages?: boolean;
  /** The map dragged or zoomed by hand. */
  onMove?: () => void;
  /** Areas, by name, drawn without their pictures: the pause map would
   * leave them out. */
  hidden?: Set<string>;
  /** Draws what each done check gave whatever the map's setting says. */
  art?: boolean;
  /** Keeps the zoom and pan under this name while the window's open, so
   * the map comes back as it was left. */
  keep?: string;
  /** Shows what the game's clock reads on the map's bottom edge, while
   * there's a game to read. */
  clock?: boolean;
}

/** The level as an SVG over its pictures, its controls over its corners:
 * wheel to zoom about the pointer, drag to pan, double-click to see it
 * whole. Link's mark, where the map around it follows him, draws itself
 * from the map's store. Its pins are memoized, so keep the callbacks
 * handed in stable. */
export function MapView({
  state,
  rows,
  all,
  doors,
  level,
  onLevel,
  picked,
  onPick,
  onMove,
  hidden,
  art,
  keep,
  corner,
  follow,
  ages = true,
  onHover,
  stones = [],
  onPickStone,
  onHoverStone,
  clock,
}: MapViewProps) {
  const frame = useMemo(() => frameOf(state, level), [state, level]);
  const whole = useMemo((): Box => frame ?? [0, 0, 1, 1], [frame]);
  const { box, setBox, svg, handlers, zoom } = useZoom(whole, onMove, keep);
  const [missing, setMissing] = useState<string[]>([]);
  const dev = usePanel((s) => s.dev.on);
  const background = useUi((s) => s.mapBackground);
  const pinSize = useUi((s) => s.mapPinSize);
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
  // Only the check pins ride the size setting, and the fan that spreads
  // overlapping pins uses the radius they're drawn at.
  const pin = r * pinSize;
  const byHash = useMemo(
    () => new Map(rows.map((r) => [r.spot.hash, r])),
    [rows],
  );
  // Only the pins drawn push each other aside. A grotto's checks and
  // stones stand at its mouth, so they ring it.
  const place = useMemo(() => placeOf(state), [state]);
  // A pin may speak for several checks on its spot (`also`).
  const rowsAt = (p: Pin, from = byHash) =>
    [p.hash, ...(p.also ?? [])].flatMap((h) => from.get(h) ?? []);
  // Kept, because every one of these is work over the whole level and the
  // map redraws on a poll: `fanOut` sorts and compares every pin against
  // every other, which is 7 ms at a thousand pins and 18 ms at two thousand.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `rowsAt` reads `byHash`, which is what its identity stands for
  const shown = useMemo(
    () => pinsOn(state, level).filter((p) => rowsAt(p).length > 0),
    [state, level, byHash],
  );
  const said = useMemo(
    () =>
      stonesOn(state, level).filter((p) =>
        stones.some((s) => s.name === p.name),
      ),
    [state, level, stones],
  );
  const spread = useMemo(
    () =>
      fanOut(
        [
          ...shown.map((p) => ({ hash: p.hash, at: place(p) })),
          ...said
            .filter((p) => p.grotto)
            .map((p) => ({ hash: stoneKey(p.name), at: place(p) })),
        ].map(({ hash, at: [x, z] }) => ({ hash, x, z })),
        pin,
      ),
    [shown, said, place, pin],
  );
  const allByHash = useMemo(
    () => new Map(all.map((r) => [r.spot.hash, r])),
    [all],
  );
  const rowsOf = (pins: Pin[], from = byHash) =>
    pins.flatMap((p) => rowsAt(p, from));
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
    <div
      className="relative min-h-0 flex-1 overflow-hidden"
      style={background ? { background } : undefined}
    >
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
                      : String(
                          shown.filter((r) => isCounted(r) && !isDone(r))
                            .length,
                        )
                  }
                  label={unseen ? `${a.label}, ${unseenNote(a)}` : a.label}
                  onOpen={() => onLevel(levelFor(state, a, level.age))}
                />
              );
            })}
          {!area && dev && <AreaWarps state={state} age={level.age} r={r} />}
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
          {said.map((p) => {
            const stone = stones.find((s) => s.name === p.name);
            if (!stone) return null;
            const [x, z] = spread.get(stoneKey(p.name)) ?? xz(p);
            return (
              <StoneMark
                key={`${p.map}-${p.name}`}
                stone={stone}
                x={x}
                z={z}
                r={r * 0.8}
                picked={picked === stoneKey(stone.name)}
                onPick={onPickStone ?? NONE}
                onHover={onHoverStone}
              />
            );
          })}
          {shown.map((p) => {
            // The check still open stands for the pin; its twins ride along.
            const at = rowsAt(p);
            const row = at.find((r) => !isDone(r)) ?? at[0];
            if (!row) return null;
            const [x, z] = spread.get(p.hash) ?? xz(p);
            return (
              <CheckPin
                key={`${p.map}-${p.hash}`}
                row={row}
                also={at.filter((r) => r !== row)}
                x={x}
                z={z}
                r={pin}
                picked={picked === p.hash}
                onPick={onPick}
                onHover={onHover}
                art={art}
              />
            );
          })}
          <FollowedLink
            state={state}
            level={level}
            r={r * (area ? 1.8 : 2.4)}
            whole={whole}
            setBox={setBox}
          />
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
        {area && isDungeon(area) && <RoomWarps area={area} age={age} />}
      </Corner>
      {corner && <Corner className="top-3 right-3">{corner}</Corner>}
      <Corner className="top-1/2 left-3 -translate-y-1/2">
        <FloorPicker state={state} level={level} onLevel={onLevel} />
      </Corner>
      {ages && (
        <Corner className="bottom-3 left-3">
          <AgePicker state={state} level={level} onLevel={onLevel} />
        </Corner>
      )}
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
      {(clock || note) && (
        <div className="map-control absolute bottom-3 left-1/2 flex -translate-x-1/2 items-center gap-2">
          {clock && <Clock />}
          {note && (
            <p
              className={cn(
                GLASS,
                "rounded-full px-3 py-1 text-ink-muted text-xs",
              )}
            >
              {note}
            </p>
          )}
        </div>
      )}
    </div>
  );
}

/** What the game's clock reads, asked again every second: nothing with
 * no game to read. Only this re-renders as it ticks. */
function Clock() {
  const clock = useClock();
  if (!clock) return null;
  return (
    <span
      className={cn(
        GLASS,
        "type-mono flex items-center gap-1.5 rounded-full px-3 py-1 text-[13px] font-medium",
      )}
    >
      {isDay(clock.hour) ? (
        <Sun aria-hidden className="size-4 shrink-0" />
      ) : (
        <Moon aria-hidden className="size-4 shrink-0" />
      )}
      {hhmm(clock)}
    </span>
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
    <div
      className={cn("map-control absolute z-10 flex flex-col gap-1", className)}
    >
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
