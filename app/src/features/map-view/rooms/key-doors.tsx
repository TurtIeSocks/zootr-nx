import type { DoorSide, KeyDoor } from "@/bindings";
import { counted, markKey } from "@/features/map-view/marks";
import { usePanelStore } from "@/features/map-view/panel-store";
import { doorsOn } from "@/features/map-view/rooms/room-spots";
import { useOutlines } from "@/features/map-view/rooms-data";
import { useSpread } from "@/features/map-view/use-spread";
import { type Box, xz } from "@/lib/map/levels";
import { useUi } from "@/stores/ui";

/** Props for {@link KeyDoors}. */
interface KeyDoorsProps {
  map: string;
  floor: string | null;
  frame: Box | null;
  r: number;
}

/** The side past the door: the one asking the most keys at the least. */
const far = (door: KeyDoor) =>
  door.into
    .filter((s) => s.keys.length > 0)
    .reduce<DoorSide | null>(
      (best, s) => (!best || (s.keys[0] ?? 0) > (best.keys[0] ?? 0) ? s : best),
      null,
    );

/** Each small-key door on the floor drawn: a padlock where its chain
 * locks stand, beside the keys the key calculator asks past it (the
 * worst spend order, a range where items change it). */
export function KeyDoors({ map, floor, frame, r }: KeyDoorsProps) {
  const outlines = useOutlines(map);

  const doors = outlines.status === "ok" ? outlines.data.doors : [];

  return (
    <g data-key-doors>
      {doorsOn(doors, floor, frame).map((d) => (
        <SizedDoor key={d.id} door={d} map={map} r={r} />
      ))}
    </g>
  );
}

/** Props for {@link DoorMark}. */
interface DoorMarkProps {
  door: KeyDoor;
  map: string;
  r: number;
  /** Where it draws, the spread having moved it off any mark it covers. */
  x: number;
  z: number;
}

/** One door's padlock and keys at radius `r`, a check pin's. Its card
 * opens on hover. */
function DoorMark({ door, map, r: p, x, z }: DoorMarkProps) {
  const { enter, leave } = usePanelStore().getState();

  const pin = markKey({ kind: "door", map, id: door.id });
  const past = far(door);
  const s = p * 0.9;

  return (
    <g
      data-door={door.id}
      data-pin={pin}
      className="pointer-events-auto"
      color="var(--color-ink)"
      // Not while a drag pans the map.
      onPointerEnter={(e) => !e.buttons && enter(pin)}
      onPointerLeave={leave}
    >
      <path
        d={`M${x - s * 0.55} ${z - s * 0.1}v${-s * 0.35}a${s * 0.55} ${s * 0.55} 0 0 1 ${s * 1.1} 0v${s * 0.35}`}
        fill="none"
        stroke="currentColor"
        strokeWidth={p * 0.22}
      />
      <rect
        x={x - s * 0.8}
        y={z - s * 0.1}
        width={s * 1.6}
        height={s * 1.1}
        rx={s * 0.15}
        fill="currentColor"
        stroke="var(--color-surface)"
        strokeWidth={p * 0.12}
      />
      {past && (
        <text
          data-keys
          x={x + s * 1.1}
          y={z + s * 0.45}
          fontSize={p * 1.1}
          dominantBaseline="central"
          stroke="var(--color-surface)"
          strokeWidth={p * 0.35}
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
function SizedDoor({ r, ...mark }: Omit<DoorMarkProps, "x" | "z">) {
  const size = useUi((s) => s.mapRoomSize);

  const spread = useSpread();

  const [x, z] =
    spread.get(markKey({ kind: "door", map: mark.map, id: mark.door.id })) ??
    xz(mark.door);

  return <DoorMark {...mark} r={r * size} x={x} z={z} />;
}
