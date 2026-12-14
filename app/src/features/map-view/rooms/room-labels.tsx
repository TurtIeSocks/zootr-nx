import type { RoomShape } from "@/bindings";
import {
  isPart,
  openPart,
  partName,
  roomKey,
  tint,
  useRooms,
} from "@/features/map-view/rooms-data";
import { xz } from "@/lib/map/levels";

/** Props for {@link RoomLabels}. */
interface RoomLabelsProps {
  map: string;
  shapes: RoomShape[];
  r: number;
}

/** Each part drawn named at its label point, which opens its card: a
 * dungeon room by its number and name, an area's part by its key, with
 * its checks counted. */
export function RoomLabels({ map, shapes, r }: RoomLabelsProps) {
  const rooms = useRooms(map);

  const known = rooms.status === "ok" ? rooms.data.rooms : [];

  return shapes.map((s) => {
    const [x, z] = xz({ at: s.label });
    const room = known.find((x) => isPart(x, s));
    const at = { map, room: s.room, part: s.part };
    const key = roomKey(at);
    const dungeon = s.floor !== null;
    // A part's own name, else in a dungeon its room's.
    const called = room?.part_name ?? (dungeon ? room?.name : null) ?? "";
    const name =
      `${dungeon ? partName(s.room, s.part) : s.part} ${called}`.trim();
    const count = room?.checks.length ?? 0;
    const label = count > 0 ? `${name} · ${count}` : name;
    return (
      // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
      <g
        key={`${s.room}:${s.part}:${s.floor}`}
        role="button"
        tabIndex={0}
        aria-label={`Part ${partName(s.room, s.part)}${called ? `, ${called}` : ""}`}
        data-pin={key}
        className="pointer-events-auto cursor-pointer"
        onClick={() => openPart(at)}
        onKeyDown={(e) => e.key === "Enter" && openPart(at)}
      >
        <text
          x={x}
          y={z}
          fontSize={r * 0.9}
          textAnchor="middle"
          dominantBaseline="central"
          stroke="var(--color-surface)"
          strokeWidth={r * 0.3}
          paintOrder="stroke"
          fill={tint(s.room, s.part)}
          className="font-semibold"
        >
          {label}
        </text>
      </g>
    );
  });
}
