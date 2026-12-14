import type { LinkLine } from "@/bindings";
import { lockOf, useOutlines, useRooms } from "@/features/map-view/rooms-data";
import { type Box, inside, xz } from "@/lib/map/levels";

/** Props for {@link KeyDoors}. */
interface KeyDoorsProps {
  map: string;
  floor: string | null;
  frame: Box | null;
  r: number;
}

/** The rooms the links through door `id` join, lowest first. */
const joined = (links: LinkLine[], id: string) =>
  [
    ...new Set(
      links
        .filter((l) => lockOf(l.line.needs) === id)
        .flatMap((l) => [l.from_room, l.to]),
    ),
  ].sort((a, b) => a - b);

/** Each small-key door on the floor drawn: a padlock where its chain
 * locks stand, which names the rooms it joins. */
export function KeyDoors({ map, floor, frame, r }: KeyDoorsProps) {
  const outlines = useOutlines(map);
  const rooms = useRooms(map);

  const doors = outlines.status === "ok" ? outlines.data.doors : [];
  const links = rooms.status === "ok" ? rooms.data.links : [];

  return doors
    .filter((d) => d.floor === floor && (!frame || inside(frame, ...xz(d))))
    .map((d) => {
      const [x, z] = xz(d);
      const rooms = joined(links, d.id);
      const s = r * 0.6;
      return (
        <g
          key={d.id}
          data-door={d.id}
          className="pointer-events-auto"
          color="var(--color-ink)"
        >
          <title>
            {rooms.length > 0
              ? `Small-key door: rooms ${rooms.join(" and ")}`
              : "Small-key door: no link names it"}
          </title>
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
        </g>
      );
    });
}
