import type { Row } from "@/bindings";
import { CheckInfo } from "@/features/check-info";
import { usePanel } from "@/features/map-view/panel-store";
import { UndealtInfo } from "@/features/map-view/undealt-info";

/** Props for {@link CardInfo}. */
interface CardInfoProps {
  row: Row;
  onClose?: () => void;
}

/** What a check's card says: that the seed didn't deal it, or all it
 * knows. It subscribes to dev mode and to whether the seed dealt the check. */
export function CardInfo({ row, onClose }: CardInfoProps) {
  const dev = usePanel((s) => s.dev.on);
  const undealt = usePanel(
    (s) => !!row.spot.hash && s.dev.undealt.has(row.spot.hash),
  );

  if (undealt) return <UndealtInfo row={row} onClose={onClose} />;

  return <CheckInfo row={row} onClose={onClose} dev={dev} />;
}
