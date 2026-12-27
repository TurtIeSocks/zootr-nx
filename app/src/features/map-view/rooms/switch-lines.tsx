import type { DevRooms, RoomDoor, RoomOutlines } from "@/bindings";
import { type DevPick, openPick, pickOf } from "@/features/map-view/dev-picks";
import { doorSwitches } from "@/features/map-view/door-links";
import { letterOf } from "@/features/map-view/game-link-marks";
import { LetterBadge } from "@/features/map-view/letter-badge";
import { markKey, switchAt } from "@/features/map-view/marks";
import { KIND_COLOR } from "@/features/map-view/object-kind";
import { Placed } from "@/features/map-view/placed";
import { switchSpread } from "@/features/map-view/rooms/room-spots";
import { useOutlines, useRooms } from "@/features/map-view/rooms-data";
import { SwitchMark } from "@/features/map-view/switch-mark";
import { Track } from "@/features/map-view/track";
import { placeIn, useSpread } from "@/features/map-view/use-spread";
import { useView3d } from "@/features/map-view/view-3d";
import type { Level, Point } from "@/lib/map/levels";
import { straight } from "@/lib/map/lines";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

/** Props for {@link SwitchLines}. */
interface SwitchLinesProps {
  map: string;
  floor: string | null;
  r: number;
  level: Level;
  onLevel: (level: Level) => void;
}

/** A door and a switch that opens it. */
interface Join {
  door: RoomDoor;
  sw: RoomOutlines["switches"][number];
}

/** What the card open joins: its door to each switch it waits for, or its
 * switch to each door it opens. A switch with no place has no line. */
function joinsOf(
  pick: DevPick,
  { doors, switches }: RoomOutlines,
  { links }: DevRooms,
): Join[] {
  return doors
    .filter((d) => pick.kind === "switch" || d.id === pick.id)
    .flatMap((door) =>
      doorSwitches(door, links)
        .filter((hash) => pick.kind === "door" || `${hash}` === pick.id)
        .flatMap((hash) => switches.filter((s) => s.hash === hash))
        .map((sw) => ({ door, sw })),
    );
}

/** While a door's or a switch's card is open (draw the logic spec, 7), a
 * line from the door to each switch that opens it. Where one of the two
 * is on another floor, the line ends at a letter over it, alike on both,
 * and a click on that goes there. It subscribes to the pick. */
export function SwitchLines({ map, ...where }: SwitchLinesProps) {
  const picked = useChecks((s) => s.picked);

  const outlines = useOutlines(map);
  const rooms = useRooms(map);

  const pick = pickOf(picked);

  if (
    !pick ||
    pick.map !== map ||
    pick.kind === "room" ||
    outlines.status !== "ok" ||
    rooms.status !== "ok"
  )
    return null;

  return (
    <g data-switch-lines>
      {joinsOf(pick, outlines.data, rooms.data).map((j, i) => (
        <SwitchLine
          key={`${j.door.id}:${j.sw.hash}`}
          {...j}
          {...where}
          map={map}
          switches={outlines.data.switches}
          letter={letterOf(i)}
          name={switchAt(rooms.data.rooms, j.sw.hash)?.sw.name ?? ""}
        />
      ))}
    </g>
  );
}

/** Props for {@link SwitchLine}. */
interface SwitchLineProps extends Join, SwitchLinesProps {
  /** Every switch on the map. */
  switches: RoomOutlines["switches"];
  letter: string;
  /** The switch's. */
  name: string;
}

/** One line at the marks' size, between where its door and its switch are
 * drawn, each spread off what it covers. */
function SwitchLine({ r, switches, ...line }: SwitchLineProps) {
  const size = useUi((s) => s.mapRoomSize);

  const spread = useSpread();

  const flat = !useView3d();

  const door = markKey({ kind: "door", map: line.map, id: line.door.id });
  const from = placeIn(spread, door, line.door);
  const to = placeIn(
    // Each at its true spot in 3D.
    flat ? switchSpread(switches, line.sw.floor, r * size) : new Map(),
    `${line.sw.hash}`,
    line.sw,
  );

  return <DrawnLine {...line} r={r * size} from={from} to={to} />;
}

/** Props for {@link DrawnLine}. */
interface DrawnLineProps extends Omit<SwitchLineProps, "switches"> {
  /** Where its door is drawn. */
  from: Point;
  /** Where its switch is. */
  to: Point;
}

/** One line, with the end each floor has: nothing on a floor with
 * neither. */
function DrawnLine({
  door,
  sw,
  map,
  floor,
  r,
  level,
  onLevel,
  letter,
  name,
  from,
  to,
}: DrawnLineProps) {
  const doorHere = door.floor === floor;
  const switchHere = sw.floor === floor;
  const away = doorHere ? sw.floor : door.floor;

  if (!doorHere && !switchHere) return null;

  return (
    <g data-switch-line={sw.hash}>
      <Track
        through={[from, to]}
        draw={straight}
        fill="none"
        stroke={KIND_COLOR.switch}
        strokeWidth={r * 0.25}
        strokeDasharray={`${r * 0.7} ${r * 0.4}`}
        className="pointer-events-none"
      />
      {switchHere && (
        <Placed at={to}>
          <SwitchMark
            hash={sw.hash}
            name={name}
            map={map}
            r={r}
            onOpen={() => openPick({ kind: "switch", map, id: `${sw.hash}` })}
          />
        </Placed>
      )}
      {!(doorHere && switchHere) && (
        // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
        <g
          data-letter={letter}
          role="button"
          tabIndex={-1}
          aria-label={`${letter}: the ${doorHere ? "switch" : "door"} is on ${away}`}
          className="pointer-events-auto cursor-pointer"
          onClick={() => onLevel({ ...level, floor: away })}
        >
          <Placed at={doorHere ? to : from}>
            <LetterBadge
              letter={letter}
              x={0}
              y={0}
              r={r}
              color={KIND_COLOR.switch ?? "currentColor"}
            />
          </Placed>
        </g>
      )}
    </g>
  );
}
