import type { DoorSide, KeyDoor } from "@/bindings";
import { counted, markKey } from "@/features/map-view/marks";
import { usePanelStore } from "@/features/map-view/panel-store";
import { useOutlines } from "@/features/map-view/rooms-data";
import { type Box, inside, xz } from "@/lib/map/levels";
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
      {doors
        .filter((d) => d.floor === floor && (!frame || inside(frame, ...xz(d))))
        .map((d) => (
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
}

/** One door's padlock and keys at radius `r`, a check pin's. Its card
 * opens on hover. */
function DoorMark({ door, map, r: p }: DoorMarkProps) {
  const { enter, leave } = usePanelStore().getState();

  const [x, z] = xz(door);
  const past = far(door);
  const s = p * 0.9;
  const pin = markKey({ kind: "door", map, id: door.id });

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

/** {@link DoorMark} at the size setting's radius, as a check's pin is: it
 * reads the setting itself, so a new size redraws each mark once. */
function SizedDoor({ r, ...mark }: DoorMarkProps) {
  const size = useUi((s) => s.mapPinSize);

  return <DoorMark {...mark} r={r * size} />;
}
