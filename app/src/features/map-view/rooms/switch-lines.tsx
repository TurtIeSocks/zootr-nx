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
import { useBeside } from "@/features/map-view/shown-levels";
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
    !(pick.kind === "door" || pick.kind === "switch") ||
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
function DrawnLine({ letter, level, onLevel, name, ...line }: DrawnLineProps) {
  const { door, sw, map, floor, r, from, to } = line;
  const doorHere = door.floor === floor;
  const switchHere = sw.floor === floor;

  if (!doorHere && !switchHere) return null;

  return (
    <g data-switch-line={sw.hash}>
      <Dashes {...line} here={doorHere} />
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
        <AwayBadge
          letter={letter}
          what={doorHere ? "switch" : "door"}
          at={doorHere ? to : from}
          floor={floor}
          away={doorHere ? sw.floor : door.floor}
          r={r}
          level={level}
          onLevel={onLevel}
        />
      )}
    </g>
  );
}

/** Props for {@link Dashes}. */
interface DashesProps
  extends Pick<DrawnLineProps, "door" | "floor" | "r" | "from" | "to"> {
  /** The door is on this floor. */
  here: boolean;
}

/** The line itself: the door's floor's to draw, where both are shown. */
function Dashes({ door, floor, here, r, from, to }: DashesProps) {
  const beside = useBeside(floor, door.floor);

  if (!here && beside) return null;

  return (
    <Track
      through={[from, to]}
      draw={straight}
      fill="none"
      stroke={KIND_COLOR.switch}
      strokeWidth={r * 0.25}
      strokeDasharray={`${r * 0.7} ${r * 0.4}`}
      className="pointer-events-none"
    />
  );
}

/** Props for {@link AwayBadge}. */
interface AwayBadgeProps
  extends Pick<DrawnLineProps, "letter" | "floor" | "r" | "level" | "onLevel"> {
  /** What's on the other floor. */
  what: "switch" | "door";
  /** Where it is, seen from above. */
  at: Point;
  away: string | null;
}

/** The letter at a line's end that's on another floor, which a click goes
 * to. None while that floor is shown too. */
function AwayBadge({
  letter,
  what,
  at,
  floor,
  away,
  r,
  level,
  onLevel,
}: AwayBadgeProps) {
  const beside = useBeside(floor, away);

  if (beside) return null;

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      data-letter={letter}
      role="button"
      tabIndex={-1}
      aria-label={`${letter}: the ${what} is on ${away}`}
      className="pointer-events-auto cursor-pointer"
      onClick={() => onLevel({ ...level, floor: away })}
    >
      <Placed at={at}>
        <LetterBadge
          letter={letter}
          x={0}
          y={0}
          r={r}
          color={KIND_COLOR.switch ?? "currentColor"}
        />
      </Placed>
    </g>
  );
}
