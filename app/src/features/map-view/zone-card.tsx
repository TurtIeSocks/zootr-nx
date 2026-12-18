import { useFloorZones } from "@/features/map-view/floor-zones-data";
import type { MapCardProps } from "@/features/map-view/map-card";
import type { Mark } from "@/features/map-view/marks";
import { SaidCard } from "@/features/map-view/said-card";
import { useAnchor } from "@/features/map-view/use-anchor";
import { zoneSaid } from "@/features/map-view/zone-surface";

/** Props for {@link ZoneCard}. */
interface ZoneCardProps extends Omit<MapCardProps, "anchor"> {
  mark: Mark;
  hash: string;
  box: React.RefObject<HTMLElement | null>;
}

/** A floor zone's card. It subscribes to its map's zones. */
export function ZoneCard({ mark, hash, box, ...card }: ZoneCardProps) {
  const anchor = useAnchor(box, hash);
  const zones = useFloorZones(mark.map);

  const zone = zones.status === "ok" ? zones.data[Number(mark.id)] : undefined;

  if (!zone) return null;

  return (
    <SaidCard
      {...card}
      anchor={anchor}
      label="Floor zone"
      said={zoneSaid(zone)}
    />
  );
}
