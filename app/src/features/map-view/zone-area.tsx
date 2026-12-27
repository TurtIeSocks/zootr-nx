import { memo, useMemo } from "react";
import type { DevRoom, MapShape } from "@/bindings";
import { Patch } from "@/features/map-view/patch";
import { roomKey, tint } from "@/features/map-view/rooms-data";
import { useZoneGrip } from "@/features/map-view/use-zone-grip";
import { zoneFloor } from "@/features/map-view/view-3d";
import { useEdited } from "@/features/map-view/zone-edit";
import { partsOf } from "@/lib/map/rings";
import { useChecks } from "@/stores/checks";

/** Props for {@link ZoneArea}. */
interface ZoneAreaProps {
  map: string;
  room: number;
  part: string;
  /** Its outline. */
  rings: MapShape["rings"];
  /** How high each of its corners is, which says which floor it takes. */
  heights: DevRoom["heights"];
  /** How high its own spot is. */
  y: number | null;
  /** Its place is hand-owned. */
  drawn: boolean;
  r: number;
}

/** A zone's floor, in its tint, which opens its card, and moves the zone
 * on a drag while every zone is edited. Brighter while its
 * card is open. Subscribes to whether it's picked, and to
 * its outline while a change to it is saved. Memoized: a map's rooms
 * read again redraw only the zone that changed. */
export const ZoneArea = memo(function ZoneArea({
  map,
  room,
  part,
  rings,
  heights,
  y,
  drawn,
  r,
}: ZoneAreaProps) {
  const at = { map, room, part };

  const lit = useChecks((s) => s.picked === roomKey(at));

  const edited = useEdited(roomKey(at));

  const grip = useZoneGrip(at, drawn);

  const colour = tint(room, part);

  // Kept: the 3D map lays each new one out again.
  const shape = useMemo(() => {
    const now = edited ? partsOf(edited) : { rings, heights };
    return { rings: now.rings, on: zoneFloor(now.heights, y) };
  }, [edited, rings, heights, y]);

  return (
    // The zone's name is its button, this the mouse's bigger target.
    <Patch
      data-zone={`${room}:${part}`}
      {...shape}
      color={colour}
      fillOpacity={lit ? 0.32 : 0.14}
      lift={0.26}
      strokeWidth={r * (lit ? 0.25 : 0.1)}
      className="pointer-events-auto cursor-pointer"
      {...grip}
    />
  );
});
