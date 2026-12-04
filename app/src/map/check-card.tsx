import type { Row } from "@/bindings";
import { CheckInfo } from "@/checks/detail";
import { cn } from "@/lib/utils";
import { useDevView } from "@/map/dev-view";
import { MapCard, type MapCardProps } from "@/map/map-card";
import { UndealtInfo } from "@/map/undealt-info";
import { WarpHere } from "@/map/warp-here";
import { Waterfall } from "@/map/waterfall";

/** Props for {@link CheckCard}. */
interface CheckCardProps extends MapCardProps {
  row: Row | undefined;
  /** Clicked, so it stays and offers to close, where hovered it goes
   * once the pointer leaves. */
  pinned: boolean;
}

/** A check's details in a card beside its mark, for the map. In dev mode
 * it shows all it knows, a check the seed didn't deal says so, it offers
 * to warp there, and once clicked it shows its logic's waterfall. */
export function CheckCard({ row, pinned, ...card }: CheckCardProps) {
  const dev = useDevView();
  if (!row) return null;
  const onClose = pinned ? card.onClose : undefined;
  return (
    <MapCard
      {...card}
      label={pinned ? "Check detail" : "Check preview"}
      className={cn(
        "overflow-auto",
        dev.on ? "max-h-[32rem] w-[28rem]" : "max-h-80 w-96",
      )}
    >
      {dev.undealt.has(row.spot.hash) ? (
        <UndealtInfo row={row} onClose={onClose} />
      ) : (
        <CheckInfo row={row} onClose={onClose} dev={dev.on} />
      )}
      <WarpHere hash={row.spot.hash} />
      {dev.on && pinned && <Waterfall hash={row.spot.hash} />}
    </MapCard>
  );
}
