import { memo } from "react";
import type { Pin, Row } from "@/bindings";
import { CheckPin } from "@/features/map-view/check-pin";
import { rowsAt } from "@/features/map-view/pin-rows";
import { useSpread } from "@/features/map-view/use-spread";
import { isDone } from "@/lib/checks/rows";
import { xz } from "@/lib/map/levels";
import { useUi } from "@/stores/ui";

/** Props for {@link CheckPins}. */
interface CheckPinsProps {
  /** The pins drawn on this level. */
  shown: Pin[];
  /** The rows the filter keeps, by hash. */
  byHash: Map<string, Row>;
  /** A pin's radius at the size setting's 1. */
  r: number;
  picked: string | null;
  onPick: (row: Row) => void;
  onHover?: (row: Row | null) => void;
  /** Draws what each done check gave whatever the map's setting says. */
  art?: boolean;
}

/** A pin for each check the map shows on this level. */
export function CheckPins({
  shown,
  byHash,
  r,
  picked,
  onPick,
  onHover,
  art,
}: CheckPinsProps) {
  const spread = useSpread();
  return shown.map((p) => {
    // The check still open stands for the pin; its twins ride along.
    const at = rowsAt(p, byHash);
    const row = at.find((r) => !isDone(r)) ?? at[0];
    if (!row) return null;
    const [x, z] = spread.get(p.hash) ?? xz(p);
    return (
      <SizedPin
        key={`${p.map}-${p.hash}`}
        row={row}
        also={at.filter((r) => r !== row)}
        x={x}
        z={z}
        r={r}
        picked={picked === p.hash}
        onPick={onPick}
        onHover={onHover}
        art={art}
      />
    );
  });
}

/** A check's pin at the size setting's radius. Memoized, and it reads the
 * setting itself, so a new size redraws each pin once, and nothing else
 * does. */
const SizedPin = memo(function SizedPin({
  r,
  ...pin
}: React.ComponentProps<typeof CheckPin>) {
  const size = useUi((s) => s.mapPinSize);
  return <CheckPin {...pin} r={r * size} />;
});
