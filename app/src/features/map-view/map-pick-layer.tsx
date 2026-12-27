import type { Area, DevRoom, EntrySpot } from "@/bindings";
import { useGameRooms } from "@/features/map-view/game-rooms-data";
import { dropMapPick } from "@/features/map-view/map-pick";
import { MapSurface } from "@/features/map-view/map-surface";
import { switchAt } from "@/features/map-view/marks";
import { usePanel } from "@/features/map-view/panel-store";
import { Placed } from "@/features/map-view/placed";
import { onFloorOf, partUnder } from "@/features/map-view/room-under";
import {
  type RoomsWhere,
  roomsWhere,
  switchesOn,
  switchSpread,
} from "@/features/map-view/rooms";
import { useOutlines, useRooms } from "@/features/map-view/rooms-data";
import { useFloors } from "@/features/map-view/shown-levels";
import { SwitchMark } from "@/features/map-view/switch-mark";
import { placeIn } from "@/features/map-view/use-spread";
import { floorOn, useView3d } from "@/features/map-view/view-3d";
import { message } from "@/lib/api";
import { type Box, isDungeon, isRoom, type Level } from "@/lib/map/levels";
import type { Corner } from "@/lib/map/rings";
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
  const outlines = useOutlines(ask.map);
  const rooms = useRooms(ask.map);
  const floors = useFloors(where.floor);

  if (outlines.status !== "ok" || rooms.status !== "ok") return null;

  return (
    <>
      <MapSurface
        tool="switch"
        frame={frame}
        onPoint={() =>
          toast.info("No switch there: logic has an entry only for those shown")
        }
      />
      {floors.map((floor) => (
        <Spots
          key={floor}
          ask={ask}
          where={{ ...where, floor }}
          switches={outlines.data.switches}
          rooms={rooms.data.rooms}
          r={r}
        />
      ))}
    </>
  );
}

/** Props for {@link Spots}. */
interface SpotsProps extends Omit<SwitchesProps, "frame"> {
  switches: EntrySpot[];
  rooms: DevRoom[];
}

/** Each switch's mark. */
function Spots({ switches, ...on }: SpotsProps) {
  const { floor, frame } = on.where;

  return switchesOn(switches, floor, frame).map((s) => (
    <Spot key={s.hash} sw={s} switches={switches} {...on} />
  ));
}

/** Props for {@link Spot}. */
interface SpotProps extends SpotsProps {
  sw: EntrySpot;
}

/** One switch's mark, a little over a door's: it reads the room marks' size
 * setting itself. */
function Spot({ sw, ask, where, switches, rooms, r }: SpotProps) {
  const setting = useUi((s) => s.mapRoomSize);

  const size = r * setting * 1.2;
  const spread = switchSpread(switches, where.floor, size);

  return (
    <Placed at={placeIn(spread, `${sw.hash}`, sw)}>
      <SwitchMark
        hash={sw.hash}
        name={switchAt(rooms, sw.hash)?.sw.name ?? ""}
        map={ask.map}
        r={size}
        onOpen={() => give(ask.take(sw.hash))}
      />
    </Placed>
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

/** The surface a click on picks the zone there, or else the room: in 3D the
 * one on the floor clicked. */
function Parts({ ask, where, dungeon, frame }: PartsProps) {
  const rooms = useRooms(ask.map);
  const drawn = useGameRooms(dungeon);
  const view = useView3d();

  const pick = async (p: Corner) => {
    if (rooms.status === "error") return toast.error(rooms.error);
    if (drawn.status === "error") return toast.error(drawn.error);
    if (rooms.status !== "ok" || drawn.status !== "ok") return;
    const floor = floorOn(view, p, where.floor);
    const game = dungeon ? (drawn.data[floor ?? ""] ?? []) : null;
    const there = await onFloorOf(rooms.data.rooms, p, view).catch(message);
    // The card may have stopped asking since.
    if (useShell.getState().pages?.mapPick !== ask) return;
    if (typeof there === "string") return toast.error(there);
    const at = partUnder(there, game, floor, p);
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
