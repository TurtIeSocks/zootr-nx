import { useFloorZones, zoneLevel } from "@/features/map-view/floor-zones-data";
import { Patch } from "@/features/map-view/patch";
import { useShell } from "@/stores/shell";

/** Props for {@link PickedZones}. */
interface PickedZonesProps {
  map: string;
  /** The dungeon floor shown, none on an area's map. */
  floor: string | null;
  r: number;
}

/** The game's floor zones picked, lit over their layer, whose see-through
 * fills would wash their colour out. Subscribes to where they are. */
export function PickedZones({ map, floor, r }: PickedZonesProps) {
  const on = useShell((s) => s.pages?.picks?.map);
  const of = useShell((s) => s.pages?.picks?.floor);

  if (on !== map || of !== floor) return null;

  return (
    <g data-picked-zones className="pointer-events-none">
      <Shapes map={map} r={r} />
    </g>
  );
}

/** Each one's shape. Subscribes to which they are. */
function Shapes({ map, r }: Omit<PickedZonesProps, "floor">) {
  const ids = useShell((s) => s.pages?.picks?.ids);

  const zones = useFloorZones(map);

  if (zones.status !== "ok") return null;

  return ids?.map((id) => {
    const zone = zones.data[id];
    return (
      zone && (
        <Patch
          key={id}
          rings={zone.rings}
          on={zoneLevel(zone.heights)}
          color="var(--color-focus)"
          fillOpacity={0.45}
          strokeWidth={r * 0.15}
        />
      )
    );
  });
}
