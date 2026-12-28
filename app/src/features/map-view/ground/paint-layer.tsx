import { useEffect, useEffectEvent, useRef, useState } from "react";
import type { Area, MapShown } from "@/bindings";
import { pickDraft } from "@/features/map-view/drafts";
import { dungeonOf } from "@/features/map-view/game-rooms-data";
import { paintNow } from "@/features/map-view/paint-tool";
import { roomsWhere } from "@/features/map-view/rooms";
import { useRooms } from "@/features/map-view/rooms-data";
import { useView3d } from "@/features/map-view/view-3d";
import type { Box, Level, Point } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";
import { DraftsLayer } from "./drafts-layer";
import { GapsLayer } from "./gaps-layer";
import { openPaintMesh, type PaintMesh } from "./paint-mesh";
import { PaintSave } from "./paint-save";
import type { Stage } from "./stage";
import { openStrokes, type Strokes } from "./strokes";
import { othersOf, usePickedZone } from "./use-picked-zone";

/** Props for {@link PaintLayer}. */
interface PaintLayerProps {
  stage: Stage;
  area: Area;
  level: Level;
  frame: Box;
  /** The state it's in. */
  shown: MapShown;
}

/** While the paint is out, the ground under its clicks, what's painted on
 * it, and its save. */
export function PaintLayer({ area, level, frame, ...props }: PaintLayerProps) {
  const on = useShell((s) => s.pages?.paint !== undefined);

  const where = roomsWhere(area, level, frame);

  if (!on || !where) return null;

  return (
    <Paint
      {...props}
      area={area.name}
      map={where.map}
      floor={where.floor}
      dungeon={dungeonOf(area)}
      picture={area.dungeon ? null : (area.pictures[level.age] ?? null)}
      frame={frame}
    />
  );
}

/** Props for {@link Paint}. */
interface PaintProps extends Pick<PaintLayerProps, "stage" | "shown"> {
  area: string;
  map: string;
  floor: string | null;
  /** The dungeon shown, by its picture, or empty off a dungeon. */
  dungeon: string;
  /** The area's picture, none in a dungeon, and where it reaches. */
  picture: string | null;
  frame: Box;
}

/** The paint, gone with the map it's on. Subscribes to the map's zones,
 * which it stays out of. */
function Paint({
  stage,
  area,
  map,
  shown,
  picture,
  frame,
  ...home
}: PaintProps) {
  const rooms = useRooms(map);
  const zones = useEffectEvent(() =>
    rooms.status === "ok" ? othersOf(rooms.data.rooms) : [],
  );

  usePickedZone(area, map, shown);

  const [open, setOpen] = useState<{
    mesh: PaintMesh;
    strokes: Strokes;
  } | null>(null);

  useEffect(() => {
    const mesh = openPaintMesh(stage);
    const strokes = openStrokes(area, shown, () => zones());
    setOpen({ mesh, strokes });
    return () => {
      mesh.close();
      strokes.close();
      setOpen(null);
    };
  }, [stage, area, shown]);

  if (!open) return null;

  return (
    <>
      <Shown mesh={open.mesh} />
      <Surface {...open} />
      <PaintSave area={area} map={map} shown={shown} {...home} />
      <GapsLayer
        mesh={open.mesh}
        area={area}
        map={map}
        floor={home.floor}
        shown={shown}
      />
      <DraftsLayer
        mesh={open.mesh}
        area={area}
        map={map}
        shown={shown}
        picture={picture}
        frame={frame}
        {...home}
      />
    </>
  );
}

/** Draws what's painted. */
function Shown({ mesh }: { mesh: PaintMesh }) {
  const painted = useShell((s) => s.pages?.paint?.painted);

  useEffect(() => {
    if (painted) mesh.show(painted);
  }, [mesh, painted]);

  return null;
}

/** Whether a drag is the tool's, and not the map's. */
const drags = () => ["brush", "eraser"].includes(paintNow()?.tool ?? "");

/** The map under the paint's clicks and drags. A drag of the bucket, and one
 * with the right button, still moves the map. */
function Surface({ mesh, strokes }: { mesh: PaintMesh; strokes: Strokes }) {
  const view = useView3d();

  const erased = useRef<Point | null>(null);
  const drawing = useRef(false);

  const spot = (e: React.PointerEvent | React.MouseEvent): Point | null => {
    const at = view?.footing(e.clientX, e.clientY);
    return at?.[2] === undefined ? null : [at[0], at[2], at[1]];
  };

  const down = (e: React.PointerEvent<SVGRectElement>) => {
    if (!drags() || e.button !== 0 || e.metaKey || e.ctrlKey) return;
    const at = spot(e);
    if (!at) return;
    // Held, the drag is the tool's and not the map's.
    e.currentTarget.setPointerCapture(e.pointerId);
    drawing.current = true;
    if (paintNow()?.tool === "brush") return strokes.start(at);
    strokes.keep();
    strokes.erase(at, at);
    erased.current = at;
  };

  const move = (e: React.PointerEvent<SVGRectElement>) => {
    if (!drags() || (e.buttons !== 0 && !drawing.current)) return;
    const at = spot(e);
    mesh.aim(at, paintNow()?.size ?? 0);
    if (!at || !drawing.current) return;
    if (!erased.current) return strokes.move(at);
    strokes.erase(erased.current, at);
    erased.current = at;
  };

  const up = () => {
    if (drawing.current) strokes.end();
    drawing.current = false;
    erased.current = null;
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the map's ground, where a click or a drag paints
    <rect
      data-paint-surface
      width="100%"
      height="100%"
      fill="transparent"
      className="pointer-events-auto cursor-crosshair"
      onClick={(e) => {
        const at = drags() ? null : spot(e);
        const tool = paintNow()?.tool;
        if (!at || tool === "gaps") return;
        if (tool === "auto") pickDraft(at);
        else void strokes.fill(at);
      }}
      onPointerDown={down}
      onPointerMove={move}
      onPointerUp={up}
      onLostPointerCapture={up}
      onPointerLeave={() => mesh.aim(null, 0)}
    />
  );
}
