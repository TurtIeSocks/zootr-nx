import { useId } from "react";
import type { LinkLine, RoomShape } from "@/bindings";
import { VIA_COLOR } from "@/features/map-view/rooms/via-color";
import { useRooms } from "@/features/map-view/rooms-data";
import { xz } from "@/lib/map/levels";

/** Props for {@link RoomLinks}. */
interface RoomLinksProps {
  map: string;
  /** The parts drawn, whose labels the links run between. */
  shapes: RoomShape[];
  r: number;
}

/** A link's tooltip: what it is, what it needs and why, and whose. */
const said = (l: LinkLine) =>
  [
    `${l.line.what} to ${l.to}${l.to_part === "a" ? "" : l.to_part}: ${l.line.needs}`,
    l.line.why,
    [l.line.yours ? "yours" : "derived", l.line.guess && "guess"]
      .filter(Boolean)
      .join(", "),
  ]
    .filter(Boolean)
    .join("\n");

/** Each link between two parts drawn, an arrow from one's label to the
 * other's, bowed to its right so a way back runs beside it. Its colour is
 * its way (walk, drop, climb…), dashed where it needs something. */
export function RoomLinks({ map, shapes, r }: RoomLinksProps) {
  const rooms = useRooms(map);
  const marker = useId();

  const links = rooms.status === "ok" ? rooms.data.links : [];
  const at = new Map(shapes.map((s) => [`${s.room}:${s.part}`, s.label]));

  return (
    <g data-room-links>
      <defs>
        <marker
          id={marker}
          viewBox="0 0 10 10"
          refX={9}
          refY={5}
          markerWidth={5}
          markerHeight={5}
          orient="auto-start-reverse"
        >
          <path d="M0 0L10 5L0 10z" fill="context-stroke" />
        </marker>
      </defs>
      {links.map((l) => {
        const a = at.get(`${l.from_room}:${l.from}`);
        const b = at.get(`${l.to}:${l.to_part}`);
        if (!a || !b || a === b) return null;
        const [[ax, az], [bx, bz]] = [xz({ at: a }), xz({ at: b })];
        const bow = 0.12;
        const cx = (ax + bx) / 2 - (bz - az) * bow;
        const cz = (az + bz) / 2 + (bx - ax) * bow;
        return (
          <path
            key={`${l.line.at.path}:${l.line.at.line}:${l.from_room}${l.from}>${l.to}${l.to_part}`}
            data-via={l.via}
            d={`M${ax} ${az}Q${cx} ${cz} ${bx} ${bz}`}
            fill="none"
            stroke={VIA_COLOR[l.via] ?? "var(--color-ink-muted)"}
            strokeWidth={r * 0.12}
            strokeDasharray={
              l.line.needs === "always" ? undefined : `${r * 0.5} ${r * 0.3}`
            }
            markerEnd={`url(#${CSS.escape(marker)})`}
            className="pointer-events-stroke"
          >
            <title>{said(l)}</title>
          </path>
        );
      })}
    </g>
  );
}
