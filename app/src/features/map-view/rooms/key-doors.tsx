import type { DoorSide, KeyDoor } from "@/bindings";
import { useOutlines } from "@/features/map-view/rooms-data";
import { type Box, inside, xz } from "@/lib/map/levels";

/** Props for {@link KeyDoors}. */
interface KeyDoorsProps {
  map: string;
  floor: string | null;
  frame: Box | null;
  r: number;
}

/** A count of keys, or its range where items or an age change it. */
const counted = (keys: number[]) =>
  keys.length > 1 ? `${keys[0]}–${keys.at(-1)}` : `${keys[0]}`;

/** The side past the door: the one asking the most keys at the least. */
const far = (door: KeyDoor) =>
  door.into
    .filter((s) => s.keys.length > 0)
    .reduce<DoorSide | null>(
      (best, s) => (!best || (s.keys[0] ?? 0) > (best.keys[0] ?? 0) ? s : best),
      null,
    );

/** A door's tooltip: the parts it leads into and the keys each asks. */
const said = (door: KeyDoor) =>
  [
    "Small-key door",
    ...door.into.map(
      (s) =>
        `into ${s.part}: ${s.keys.length ? `${counted(s.keys)} keys` : "no key asked"}`,
    ),
    door.into.length === 0 && "no link names it",
  ]
    .filter(Boolean)
    .join("\n");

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
        .map((d) => {
          const [x, z] = xz(d);
          const past = far(d);
          const s = r * 0.6;
          return (
            <g
              key={d.id}
              data-door={d.id}
              className="pointer-events-auto"
              color="var(--color-ink)"
            >
              <title>{said(d)}</title>
              <path
                d={`M${x - s * 0.55} ${z - s * 0.1}v${-s * 0.35}a${s * 0.55} ${s * 0.55} 0 0 1 ${s * 1.1} 0v${s * 0.35}`}
                fill="none"
                stroke="currentColor"
                strokeWidth={r * 0.15}
              />
              <rect
                x={x - s * 0.8}
                y={z - s * 0.1}
                width={s * 1.6}
                height={s * 1.1}
                rx={s * 0.15}
                fill="currentColor"
                stroke="var(--color-surface)"
                strokeWidth={r * 0.08}
              />
              {past && (
                <text
                  data-keys
                  x={x + s * 1.1}
                  y={z + s * 0.45}
                  fontSize={r * 0.9}
                  dominantBaseline="central"
                  stroke="var(--color-surface)"
                  strokeWidth={r * 0.3}
                  paintOrder="stroke"
                  fill="currentColor"
                  className="font-semibold"
                >
                  {`🔑${counted(past.keys)}`}
                </text>
              )}
            </g>
          );
        })}
    </g>
  );
}
