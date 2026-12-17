import type { MapCardProps } from "@/features/map-view/map-card";
import type { Mark } from "@/features/map-view/marks";
import { objectSaid } from "@/features/map-view/object-kind";
import { useObjects } from "@/features/map-view/objects-data";
import { SaidCard } from "@/features/map-view/said-card";
import { useAnchor } from "@/features/map-view/use-anchor";

/** Props for {@link ObjectCard}. */
interface ObjectCardProps extends Omit<MapCardProps, "anchor"> {
  mark: Mark;
  hash: string;
  box: React.RefObject<HTMLElement | null>;
}

/** An object's card. It subscribes to its map's objects. */
export function ObjectCard({ mark, hash, box, ...card }: ObjectCardProps) {
  const anchor = useAnchor(box, hash);
  const objects = useObjects(mark.map);

  const object =
    objects.status === "ok" ? objects.data[Number(mark.id)] : undefined;

  if (!object) return null;

  return (
    <SaidCard
      {...card}
      anchor={anchor}
      label="Object"
      said={objectSaid(object)}
    />
  );
}
