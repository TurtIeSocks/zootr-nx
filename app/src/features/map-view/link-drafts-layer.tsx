import type { Area } from "@/bindings";
import { LinkDraftArrow } from "@/features/map-view/link-draft-arrow";
import { isPart, useRooms } from "@/features/map-view/rooms-data";
import { useFloors } from "@/features/map-view/shown-levels";
import { useOpenPairs } from "@/features/map-view/use-open-pairs";
import { isDungeon, type Level } from "@/lib/map/levels";
import { useShell } from "@/stores/shell";

/** Props for {@link LinkDraftsLayer}. */
interface LinkDraftsLayerProps {
  area: Area | undefined;
  level: Level;
  r: number;
}

/** The link drafts on the map shown, while they're out. */
export function LinkDraftsLayer({ area, level, r }: LinkDraftsLayerProps) {
  const map = useShell((s) => s.pages?.linkDrafts?.map);

  if (!map || !area || area.maps[level.age] !== map) return null;

  return (
    <Arrows map={map} floor={isDungeon(area) ? level.floor : null} r={r} />
  );
}

/** Props for {@link Arrows}. */
interface ArrowsProps {
  map: string;
  /** The dungeon floor shown, none off a dungeon. */
  floor: string | null;
  r: number;
}

/** An arrow for each draft that leaves a zone on a floor shown. */
function Arrows({ map, floor, r }: ArrowsProps) {
  const pairs = useOpenPairs(map);
  const rooms = useRooms(map);
  const floors = useFloors(floor);

  if (rooms.status !== "ok") return null;

  const on = ({ room, at }: (typeof pairs)[number]["there"]) => {
    const zone = { room, part: at.from };
    const its = rooms.data.rooms.find((r) => isPart(r, zone))?.floor;
    return floor === null || floors.includes(its ?? null);
  };

  return (
    <g data-link-drafts>
      {pairs
        .filter((p) => on(p.there))
        .map((pair) => (
          <LinkDraftArrow key={pair.key} pair={pair} r={r} />
        ))}
    </g>
  );
}
