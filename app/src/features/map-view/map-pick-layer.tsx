import type { Area } from "@/bindings";
import { useGameRooms } from "@/features/map-view/game-rooms-data";
import { dropMapPick } from "@/features/map-view/map-pick";
import { MapSurface } from "@/features/map-view/map-surface";
import { switchAt } from "@/features/map-view/marks";
import { usePanel } from "@/features/map-view/panel-store";
import { partUnder } from "@/features/map-view/room-under";
import {
  type RoomsWhere,
  roomsWhere,
  switchesOn,
  switchSpread,
} from "@/features/map-view/rooms";
import { useOutlines, useRooms } from "@/features/map-view/rooms-data";
import { SwitchMark } from "@/features/map-view/switch-mark";
import { type Box, isDungeon, isRoom, type Level, xz } from "@/lib/map/levels";
import { toast } from "@/lib/toast";
import type { MapPick } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

/** Props for {@link MapPickLayer}. */
interface MapPickLayerProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  frame: Box;
  r: number;
}

/** While a card asks for a click on the map shown (draw the logic spec, 6
 * and 7), the map under it, over every other mark: its switches to pick
 * from, or its rooms and zones. Not on the minimap, which has no card. */
export function MapPickLayer({ area, level, frame, r }: MapPickLayerProps) {
  const ask = useShell((s) => s.pages?.mapPick);

  const dev = usePanel((s) => s.dev.on && !s.bare);

  const where = roomsWhere(area, level, frame);

  if (!ask || !dev || !area || !where || where.map !== ask.map) return null;

  if (ask.want === "switch")
    return <Switches ask={ask} where={where} frame={frame} r={r} />;

  return (
    <Parts
      ask={ask}
      where={where}
      // A grotto's plan is a piece of its area's map.
      dungeon={isDungeon(area) && !isRoom(area) ? area.pictures[0] : ""}
      frame={frame}
    />
  );
}

/** Hands `take` what was clicked, and stops asking unless it says why it
 * can't be. */
function give(why: string | undefined) {
  if (why) toast.info(why);
  else dropMapPick();
}

/** Props for {@link Switches}. */
interface SwitchesProps {
  ask: Extract<MapPick, { want: "switch" }>;
  where: RoomsWhere;
  frame: Box;
  r: number;
}

/** Each switch of the logic on the floor shown, to click. A click beside
 * them says what can be picked. */
function Switches({ ask, where, frame, r }: SwitchesProps) {
  const setting = useUi((s) => s.mapRoomSize);

  const outlines = useOutlines(ask.map);
  const rooms = useRooms(ask.map);

  if (outlines.status !== "ok" || rooms.status !== "ok") return null;

  // A little over a door's.
  const size = r * setting * 1.2;
  const spread = switchSpread(outlines.data.switches, where.floor, size);

  return (
    <>
      <MapSurface
        tool="switch"
        frame={frame}
        onPoint={() =>
          toast.info("No switch there: logic has an entry only for those shown")
        }
      />
      {switchesOn(outlines.data.switches, where.floor, where.frame).map((s) => {
        const [x, z] = spread.get(`${s.hash}`) ?? xz(s);
        return (
          <SwitchMark
            key={s.hash}
            hash={s.hash}
            name={switchAt(rooms.data.rooms, s.hash)?.sw.name ?? ""}
            map={ask.map}
            x={x}
            z={z}
            r={size}
            onOpen={() => give(ask.take(s.hash))}
          />
        );
      })}
    </>
  );
}

/** Props for {@link Parts}. */
interface PartsProps {
  ask: Extract<MapPick, { want: "part" }>;
  where: RoomsWhere;
  /** The dungeon shown, by its picture, or empty off a dungeon. */
  dungeon: string;
  frame: Box;
}

/** The surface a click on picks the zone there, or else the room. */
function Parts({ ask, where, dungeon, frame }: PartsProps) {
  const rooms = useRooms(ask.map);
  const drawn = useGameRooms(dungeon);

  const pick = (p: [number, number]) => {
    if (rooms.status === "error") return toast.error(rooms.error);
    if (drawn.status === "error") return toast.error(drawn.error);
    if (rooms.status !== "ok" || drawn.status !== "ok") return;
    const at = partUnder(
      rooms.data.rooms,
      dungeon ? (drawn.data[where.floor ?? ""] ?? []) : null,
      where.floor,
      p,
    );
    give(
      typeof at === "string" ? at : ask.take({ room: at.room, part: at.part }),
    );
  };

  return (
    <MapSurface
      tool="part"
      frame={frame}
      onPoint={pick}
      waiting={rooms.status === "loading" || drawn.status === "loading"}
    />
  );
}
