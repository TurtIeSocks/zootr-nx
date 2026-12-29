import { hookSaid } from "@/features/map-view/hook-said";
import type { MapCardProps } from "@/features/map-view/map-card";
import type { Mark } from "@/features/map-view/marks";
import { SaidCard } from "@/features/map-view/said-card";
import { useAnchor } from "@/features/map-view/use-anchor";
import { useTargets } from "@/features/map-view/use-targets";

/** Props for {@link HookCard}. */
interface HookCardProps extends Omit<MapCardProps, "anchor"> {
  mark: Mark;
  hash: string;
  box: React.RefObject<HTMLElement | null>;
}

/** The card of a hookshot target, or of a check Link fetches. It subscribes
 * to its map's. */
export function HookCard({ mark, hash, box, ...card }: HookCardProps) {
  const anchor = useAnchor(box, hash);
  const targets = useTargets(mark.map);

  const target = targets.find((t) => t.id === mark.id);

  if (!target) return null;

  return (
    <SaidCard
      {...card}
      anchor={anchor}
      label={target.comes ? "Fetched check" : "Hookshot target"}
      said={hookSaid(target.hook, target.comes)}
    />
  );
}
