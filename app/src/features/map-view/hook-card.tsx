import { hookSaid } from "@/features/map-view/hook-said";
import { useHooks } from "@/features/map-view/hooks-data";
import type { MapCardProps } from "@/features/map-view/map-card";
import type { Mark } from "@/features/map-view/marks";
import { SaidCard } from "@/features/map-view/said-card";
import { useAnchor } from "@/features/map-view/use-anchor";

/** Props for {@link HookCard}. */
interface HookCardProps extends Omit<MapCardProps, "anchor"> {
  mark: Mark;
  hash: string;
  box: React.RefObject<HTMLElement | null>;
}

/** A hookshot target's card. It subscribes to its map's targets. */
export function HookCard({ mark, hash, box, ...card }: HookCardProps) {
  const anchor = useAnchor(box, hash);
  const hooks = useHooks(mark.map);

  const hook = hooks.status === "ok" ? hooks.data[Number(mark.id)] : undefined;

  if (!hook) return null;

  return (
    <SaidCard
      {...card}
      anchor={anchor}
      label="Hookshot target"
      said={hookSaid(hook)}
    />
  );
}
