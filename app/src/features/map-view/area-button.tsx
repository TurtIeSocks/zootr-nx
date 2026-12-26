import { SquareDashed } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { usePanel } from "@/features/map-view/panel-store";
import { openPart, useRooms } from "@/features/map-view/rooms-data";
import { areaOf, isDungeon } from "@/lib/map/levels";

/** Opens the overworld area shown's own card (hand-owned places spec, C3),
 * where a dungeon's rooms open from their floors. */
export function AreaButton() {
  const state = usePanel((s) => s.state);
  const level = usePanel((s) => s.level);

  const area = areaOf(state, level);
  const map = area && !isDungeon(area) ? area.maps[level.age] : null;

  if (!map) return null;

  return <OpenArea map={map} />;
}

/** The button, once `map`'s rooms are read. Subscribes to them. */
function OpenArea({ map }: { map: string }) {
  const rooms = useRooms(map);

  const own =
    rooms.status === "ok" ? rooms.data.rooms.find((r) => r.part === "a") : null;

  if (!own) return null;

  return (
    <TipButton
      label="Area"
      className="shadow-md"
      tip="This area's zones, links and checks"
      onClick={() => openPart({ map, room: own.room, part: "a" })}
    >
      <SquareDashed />
    </TipButton>
  );
}
