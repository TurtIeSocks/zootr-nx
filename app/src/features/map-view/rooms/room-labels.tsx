import type { RoomShape } from "@/bindings";
import {
  isPart,
  partName,
  roomKey,
  tint,
  useRooms,
} from "@/features/map-view/rooms-data";
import { xz } from "@/lib/map/levels";
import { useChecks } from "@/stores/checks";

/** Props for {@link RoomLabels}. */
interface RoomLabelsProps {
  map: string;
  shapes: RoomShape[];
  r: number;
}

/** Opens part `key`'s card. */
const open = (key: string) => useChecks.setPath("picked", key);

/** Each part drawn named at its label point, which opens its card: a
 * dungeon room by its number and name, an area's part by its key, with
 * its checks counted. */
export function RoomLabels({ map, shapes, r }: RoomLabelsProps) {
  const rooms = useRooms(map);

  const known = rooms.status === "ok" ? rooms.data.rooms : [];

  return shapes.map((s) => {
    const [x, z] = xz({ at: s.label });
    const room = known.find((x) => isPart(x, s));
    const key = roomKey({ map, room: s.room, part: s.part });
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
        onClick={() => open(key)}
        onKeyDown={(e) => e.key === "Enter" && open(key)}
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
