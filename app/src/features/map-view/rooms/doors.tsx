import type { DoorSide, RoomDoor } from "@/bindings";
import { openPick, pickKey } from "@/features/map-view/dev-picks";
import { type Hold, holdOf } from "@/features/map-view/door-links";
import {
  counted,
  DOOR_TITLE,
  doorName,
  markKey,
} from "@/features/map-view/marks";
import { usePanelStore } from "@/features/map-view/panel-store";
import { Placed } from "@/features/map-view/placed";
import { Padlock } from "@/features/map-view/rooms/padlock";
import { doorsOn } from "@/features/map-view/rooms/room-spots";
import { useOutlines, useRooms } from "@/features/map-view/rooms-data";
import { SwitchGlyph } from "@/features/map-view/switch-glyph";
import { usePlace } from "@/features/map-view/use-spread";
import type { Box } from "@/lib/map/levels";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

/** Props for {@link Doors}. */
interface DoorsProps {
  map: string;
  floor: string | null;
  frame: Box | null;
  r: number;
}

/** The side past the door: the one asking the most keys at the least. */
const far = (door: RoomDoor) =>
  door.into
    .filter((s) => s.keys.length > 0)
    .reduce<DoorSide | null>(
      (best, s) => (!best || (s.keys[0] ?? 0) > (best.keys[0] ?? 0) ? s : best),
      null,
    );

/** Each door between two rooms on the floor drawn (draw the logic spec,
 * 6), by what holds it shut: a padlock beside the keys the key calculator
 * asks past it (the worst spend order, a range where items change it), a
 * boss's padlock, a switch, or a plain dot. */
export function Doors({ map, floor, frame, r }: DoorsProps) {
  const outlines = useOutlines(map);
  const rooms = useRooms(map);

  if (outlines.status !== "ok" || rooms.status !== "ok") return null;

  return (
    <g data-doors>
      {doorsOn(outlines.data.doors, floor, frame).map((d) => (
        <SizedDoor
          key={d.id}
          door={d}
          hold={holdOf(d, rooms.data.links)}
          name={doorName(d, rooms.data.rooms)}
          map={map}
          r={r}
        />
      ))}
    </g>
  );
}

/** Props for {@link DoorMark}. */
interface DoorMarkProps {
  door: RoomDoor;
  hold: Hold;
  /** The rooms it's between. */
  name: string;
  map: string;
  r: number;
}

/** One door's mark at radius `r`, a check pin's, ringed while its card is
 * open. What it says shows on hover, and a click opens its card. */
function DoorMark({ door, hold, name, map, r }: DoorMarkProps) {
  const { enter, leave, unhover } = usePanelStore().getState();

  const pin = markKey({ kind: "door", map, id: door.id });
  const past = far(door);

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      data-door={door.id}
      data-hold={hold}
      data-pin={pin}
      role="button"
      tabIndex={-1}
      aria-label={`${DOOR_TITLE[hold]}: ${name}`}
      className="pointer-events-auto cursor-pointer"
      color={hold === "boss" ? "var(--color-gold)" : "var(--color-ink)"}
      // Not while a drag pans the map.
      onPointerEnter={(e) => !e.buttons && enter(pin)}
      onPointerLeave={leave}
      onClick={() => {
        unhover();
        openPick({ kind: "door", map, id: door.id });
      }}
    >
      <DoorRing pick={pickKey({ kind: "door", map, id: door.id })} r={r} />
      {(hold === "key" || hold === "boss") && (
        <Padlock r={hold === "boss" ? r * 1.25 : r} />
      )}
      {hold === "switch" && <SwitchGlyph r={r * 0.9} />}
      {hold === "free" && (
        <circle
          r={r * 0.5}
          fill="currentColor"
          stroke="var(--color-surface)"
          strokeWidth={r * 0.16}
        />
      )}
      {past && (
        <text
          data-keys
          x={r}
          y={r * 0.4}
          fontSize={r * 1.1}
          dominantBaseline="central"
          stroke="var(--color-surface)"
          strokeWidth={r * 0.35}
          paintOrder="stroke"
          fill="currentColor"
          className="font-semibold"
        >
          {`🔑${counted(past.keys)}`}
        </text>
      )}
    </g>
  );
}

/** {@link DoorMark} at its size setting's radius, as a check's pin is, and
 * where the spread puts it: it reads both itself, so a change redraws each
 * mark once. */
function SizedDoor({ r, ...mark }: DoorMarkProps) {
  const size = useUi((s) => s.mapRoomSize);

  const at = usePlace(
    markKey({ kind: "door", map: mark.map, id: mark.door.id }),
    mark.door,
  );

  return (
    <Placed at={at}>
      <DoorMark {...mark} r={r * size} />
    </Placed>
  );
}

/** Props for {@link DoorRing}. */
interface DoorRingProps {
  /** The pick that opens the door's card. */
  pick: string;
  r: number;
}

/** The ring round a door whose card is open, and otherwise only where its
 * mark takes the pointer. */
function DoorRing({ pick, r }: DoorRingProps) {
  const lit = useChecks((s) => s.picked === pick);

  return (
    <circle
      r={r * 1.35}
      fill="transparent"
      stroke={lit ? "var(--color-focus)" : "none"}
      strokeWidth={r * 0.25}
    />
  );
}
