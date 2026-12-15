import type { Row } from "@/bindings";
import { CardInfo } from "@/features/map-view/card-info";
import { ChainText } from "@/features/map-view/chain-text";
import { MapCard, type MapCardProps } from "@/features/map-view/map-card";
import { usePanel } from "@/features/map-view/panel-store";
import { WarpHere } from "@/features/map-view/warp-here";
import { Waterfall } from "@/features/map-view/waterfall";
import { cn } from "@/lib/utils";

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
  const dev = usePanel((s) => s.dev.on);

  if (!row) return null;

  const onClose = pinned ? card.onClose : undefined;

  return (
    <MapCard
      {...card}
      label={pinned ? "Check detail" : "Check preview"}
      className={cn(
        "overflow-auto",
        dev ? "max-h-[32rem] w-[28rem]" : "max-h-80 w-96",
      )}
    >
      <CardInfo row={row} onClose={onClose} />
      <WarpHere hash={row.spot.hash} />
      {pinned && <ChainText hash={row.spot.hash} />}
      {dev && pinned && <Waterfall hash={row.spot.hash} />}
    </MapCard>
  );
}
