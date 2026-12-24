import type { DevRooms, RoomDoor, RoomOutlines } from "@/bindings";
import { type DevPick, openPick, pickOf } from "@/features/map-view/dev-picks";
import { doorSwitches } from "@/features/map-view/door-links";
import { letterOf } from "@/features/map-view/game-link-marks";
import { LetterBadge } from "@/features/map-view/letter-badge";
import { markKey, switchAt } from "@/features/map-view/marks";
import { KIND_COLOR } from "@/features/map-view/object-kind";
import { switchSpread } from "@/features/map-view/rooms/room-spots";
import { useOutlines, useRooms } from "@/features/map-view/rooms-data";
import { SwitchMark } from "@/features/map-view/switch-mark";
import { useSpread } from "@/features/map-view/use-spread";
import { type Level, xz } from "@/lib/map/levels";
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

  const from =
    spread.get(markKey({ kind: "door", map: line.map, id: line.door.id })) ??
    xz(line.door);
  const to =
    switchSpread(switches, line.sw.floor, r * size).get(`${line.sw.hash}`) ??
    xz(line.sw);

  return <DrawnLine {...line} r={r * size} from={from} to={to} />;
}

/** Props for {@link DrawnLine}. */
interface DrawnLineProps extends Omit<SwitchLineProps, "switches"> {
  /** Where its door is drawn. */
  from: readonly [number, number];
  /** Where its switch is. */
  to: readonly [number, number];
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
  from: [x1, z1],
  to: [x2, z2],
}: DrawnLineProps) {
  const doorHere = door.floor === floor;
  const switchHere = sw.floor === floor;
  const away = doorHere ? sw.floor : door.floor;

  if (!doorHere && !switchHere) return null;

  return (
    <g data-switch-line={sw.hash}>
      <line
        x1={x1}
        y1={z1}
        x2={x2}
        y2={z2}
        stroke={KIND_COLOR.switch}
        strokeWidth={r * 0.25}
        strokeDasharray={`${r * 0.7} ${r * 0.4}`}
        className="pointer-events-none"
      />
      {switchHere && (
        <SwitchMark
          hash={sw.hash}
          name={name}
          map={map}
          x={x2}
          z={z2}
          r={r}
          onOpen={() => openPick({ kind: "switch", map, id: `${sw.hash}` })}
        />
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
          <LetterBadge
            letter={letter}
            x={doorHere ? x2 : x1}
            y={doorHere ? z2 : z1}
            r={r}
            color={KIND_COLOR.switch ?? "currentColor"}
          />
        </g>
      )}
    </g>
  );
}
