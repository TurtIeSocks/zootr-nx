import type { Area } from "@/bindings";
import { useGameRooms } from "@/features/map-view/game-rooms-data";
import { MapSurface } from "@/features/map-view/map-surface";
import { addCorner, startOutline } from "@/features/map-view/outline-draft";
import { usePanel } from "@/features/map-view/panel-store";
import { roomUnder } from "@/features/map-view/room-under";
import { roomsWhere } from "@/features/map-view/rooms";
import { openPart, useRooms } from "@/features/map-view/rooms-data";
import { type Box, isDungeon, isRoom, type Level } from "@/lib/map/levels";
import { toast } from "@/lib/toast";
import { useShell } from "@/stores/shell";

/** Props for {@link PenLayer}. */
interface PenLayerProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  frame: Box;
}

/** While the Draw button's pen is out in dev mode, the map under the click
 * that puts a new zone's first corner. Not on the minimap, which has no
 * button for it. */
export function PenLayer({ area, level, frame }: PenLayerProps) {
  const on = useShell((s) => s.pages?.pen);

  const dev = usePanel((s) => s.dev.on && !s.bare);

  const where = roomsWhere(area, level, frame);

  if (!on || !dev || !area || !where) return null;

  return (
    <Pen
      map={where.map}
      floor={where.floor}
      // A grotto's plan is a piece of its area's map.
      dungeon={isDungeon(area) && !isRoom(area) ? area.pictures[0] : ""}
      frame={frame}
    />
  );
}

/** Props for {@link Pen}. */
interface PenProps {
  map: string;
  floor: string | null;
  /** The dungeon shown, by its picture, or empty off a dungeon. */
  dungeon: string;
  frame: Box;
}

/** The surface. A click in a room starts a zone there and opens the room's
 * card, and one anywhere else says why not. Subscribes to the map's
 * rooms. */
function Pen({ map, floor, dungeon, frame }: PenProps) {
  const rooms = useRooms(map);
  const drawn = useGameRooms(dungeon);

  const start = (p: [number, number]) => {
    if (rooms.status === "error") return toast.error(rooms.error);
    if (drawn.status === "error") return toast.error(drawn.error);
    if (rooms.status !== "ok" || drawn.status !== "ok") return;
    const room = roomUnder(
      rooms.data.rooms,
      dungeon ? (drawn.data[floor ?? ""] ?? []) : null,
      p,
    );
    if (typeof room === "string") return toast.info(room);
    startOutline({ map, leaf: room.leaf, room: room.room, zone: null, floor });
    addCorner(p);
    openPart({ map, room: room.room, part: "a" });
  };

  return (
    <MapSurface
      tool="pen"
      frame={frame}
      onPoint={start}
      waiting={rooms.status === "loading" || drawn.status === "loading"}
    />
  );
}
