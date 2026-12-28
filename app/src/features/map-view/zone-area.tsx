import { type ComponentProps, memo, useMemo } from "react";
import type { DevRoom, MapShape } from "@/bindings";
import { FlatZone } from "@/features/map-view/flat-zone";
import { Patch } from "@/features/map-view/patch";
import { roomKey, tint } from "@/features/map-view/rooms-data";
import { halvesOf, splits } from "@/features/map-view/split-tool";
import { useCovered } from "@/features/map-view/use-covered";
import { useZoneGrip } from "@/features/map-view/use-zone-grip";
import { useView3d, zoneFloor } from "@/features/map-view/view-3d";
import { useEdited } from "@/features/map-view/zone-edit";
import { partsOf } from "@/lib/map/rings";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

/** Props for {@link ZoneArea}. */
interface ZoneAreaProps {
  map: string;
  room: number;
  part: string;
  /** Its outline. */
  rings: MapShape["rings"];
  /** How high each of its corners is, which says which floor it takes. */
  heights: DevRoom["heights"];
  /** They were kept with it, and aren't its spot's. */
  measured: boolean;
  /** How high its own spot is. */
  y: number | null;
  /** Its place is hand-owned. */
  drawn: boolean;
  r: number;
}

/** A zone's floor, in its tint, as solid as the Debug menu says, which opens its card, and moves the zone
 * on a drag while every zone is edited. Brighter while its
 * card is open, and white while it's picked to join.
 * Subscribes to both, and to
 * its outline while a change to it is saved. Memoized: a map's rooms
 * read again redraw only the zone that changed. */
export const ZoneArea = memo(function ZoneArea({
  map,
  room,
  part,
  rings,
  heights,
  measured,
  y,
  drawn,
  r,
}: ZoneAreaProps) {
  const fill = useUi((s) => s.mapZoneFill);

  const view = useView3d();

  const at = { map, room, part };

  const lit = useChecks((s) => s.picked === roomKey(at));

  const joins = useShell((s) => s.pages?.joins?.zones.includes(roomKey(at)));

  // Its halves show in its place.
  const halved = useShell(
    ({ pages }) => halvesOf(pages?.split).length > 0 && splits(pages, at),
  );

  const edited = useEdited(roomKey(at));

  const grip = useZoneGrip(at, drawn);

  // The zone's name is its button, this the mouse's bigger target.
  const look = {
    "data-zone": `${room}:${part}`,
    "data-joins": joins || undefined,
    color: joins ? "var(--color-ink)" : tint(room, part),
    fillOpacity: halved ? 0 : joins ? 0.65 : lit ? fill + 0.18 : fill,
    lift: fill + 0.12,
    strokeWidth: r * (joins ? 0.45 : lit ? 0.3 : 0.18),
    className: "pointer-events-auto cursor-pointer",
    ...grip,
  };

  // Kept: the 3D map lays each new one out again.
  const shape = useMemo(() => {
    const now = edited ? partsOf(edited) : { rings, heights };
    return { rings: now.rings, on: zoneFloor(now.heights, y) };
  }, [edited, rings, heights, y]);

  if (view) return <Patch {...shape} {...look} />;

  return (
    <Flat
      map={map}
      saved={
        measured && !edited ? { rings, on: zoneFloor(heights, y) } : undefined
      }
      rings={shape.rings}
      {...look}
    />
  );
});

/** Props for {@link Flat}. */
interface FlatProps extends Omit<ComponentProps<typeof FlatZone>, "covered"> {
  map: string;
  /** It on its own floor: none for a zone drawn on the 2D map, on the
   * floor that shows, nor while a change to it is saved. */
  saved: MapShape | undefined;
}

/** It on the 2D map. */
function Flat({ map, saved, ...look }: FlatProps) {
  const covered = useCovered(map, saved);

  return <FlatZone {...look} covered={covered} />;
}
