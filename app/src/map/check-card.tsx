import type { Row } from "@/bindings";
import { CheckInfo } from "@/checks/detail";
import { MapCard, type MapCardProps } from "@/map/map-card";

/** Props for {@link CheckCard}. */
interface CheckCardProps extends MapCardProps {
  row: Row | undefined;
  /** Clicked, so it stays and offers to close, where hovered it goes
   * once the pointer leaves. */
  pinned: boolean;
}

/** A check's details in a card beside its mark, for the map. */
export function CheckCard({ row, pinned, ...card }: CheckCardProps) {
  if (!row) return null;
  return (
    <MapCard
      {...card}
      label={pinned ? "Check detail" : "Check preview"}
      className="max-h-80 w-96 overflow-auto"
    >
      <CheckInfo row={row} onClose={pinned ? card.onClose : undefined} />
    </MapCard>
  );
}
