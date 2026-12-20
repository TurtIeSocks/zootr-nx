import { SquareDashed } from "lucide-react";
import type { Area } from "@/bindings";
import { Button } from "@/components/ui/button";
import { usePanel } from "@/features/map-view/panel-store";
import { openPart, useRooms } from "@/features/map-view/rooms-data";

/** Props for {@link AreaButton}. */
interface AreaButtonProps {
  /** The overworld area shown. */
  area: Area;
  age: 0 | 1;
}

/** Dev mode's button that opens an overworld area's own card (hand-owned
 * places spec, C3), where a dungeon's rooms open from their floors. */
export function AreaButton({ area, age }: AreaButtonProps) {
  const on = usePanel((s) => s.dev.on);

  const map = area.maps[age] ?? null;

  const rooms = useRooms(on ? map : null);

  const own =
    rooms.status === "ok" ? rooms.data.rooms.find((r) => r.part === "a") : null;

  if (!on || !map || !own) return null;

  return (
    <Button
      size="sm"
      variant="secondary"
      className="h-8 shadow-md"
      onClick={() => openPart({ map, room: own.room, part: "a" })}
    >
      <SquareDashed />
      Area
    </Button>
  );
}
