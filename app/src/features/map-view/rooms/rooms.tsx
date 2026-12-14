import type { Area } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import { RoomsOn } from "@/features/map-view/rooms/rooms-on";
import { type Box, isDungeon, type Level } from "@/lib/map/levels";
import { useUi } from "@/stores/ui";

/** Props for {@link Rooms}. */
interface RoomsProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  frame: Box;
  r: number;
}

/** Dev mode's Rooms layer (map rooms layer spec): the logic's rooms and
 * parts outlined over an area's or a dungeon floor's picture, with their
 * links and small-key doors, while dev mode and the layer are on. */
export function Rooms({ area, level, frame, r }: RoomsProps) {
  const shown = useUi((s) => s.mapRooms);

  const dev = usePanel((s) => s.dev.on);

  const map = area?.maps[level.age];

  if (!dev || !shown || !area || !map) return null;

  const dungeon = isDungeon(area);

  return (
    <RoomsOn
      map={map}
      floor={dungeon ? level.floor : null}
      frame={dungeon ? null : frame}
      r={r}
    />
  );
}
