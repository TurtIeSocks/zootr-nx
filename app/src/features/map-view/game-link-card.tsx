import { linkMarks } from "@/features/map-view/game-link-marks";
import { useGameLinks } from "@/features/map-view/game-links-data";
import type { MapCardProps } from "@/features/map-view/map-card";
import type { Mark } from "@/features/map-view/marks";
import { SaidCard } from "@/features/map-view/said-card";
import { useAnchor } from "@/features/map-view/use-anchor";

/** Props for {@link GameLinkCard}. */
interface GameLinkCardProps extends Omit<MapCardProps, "anchor"> {
  mark: Mark;
  hash: string;
  box: React.RefObject<HTMLElement | null>;
}

/** A game room link dot's card: the rooms it joins and each way through
 * it. It subscribes to its map's links. */
export function GameLinkCard({ mark, hash, box, ...card }: GameLinkCardProps) {
  const anchor = useAnchor(box, hash);
  const links = useGameLinks(mark.map);

  const floor = mark.id.split("@")[0] ?? "";
  const dot =
    links.status === "ok"
      ? linkMarks(links.data, floor).find((m) => m.id === mark.id)
      : undefined;

  if (!dot) return null;

  return (
    <SaidCard
      {...card}
      anchor={anchor}
      label="Link"
      said={[[dot.title, ...dot.lines]]}
    />
  );
}
