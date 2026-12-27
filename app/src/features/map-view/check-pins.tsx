import { memo, useRef } from "react";
import type { Pin, Row } from "@/bindings";
import { CheckPin } from "@/features/map-view/check-pin";
import { rowsAt } from "@/features/map-view/pin-rows";
import { Placed } from "@/features/map-view/placed";
import { usePlace } from "@/features/map-view/use-spread";
import { isDone } from "@/lib/checks/rows";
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
  /** Each pin's twins as last drawn, so a pin whose twins didn't change gets
   * the same array and its memo holds. */
  const kept = useRef(new Map<string, Row[]>());

  return shown.map((p) => {
    // The check still open stands for the pin; its twins ride along.
    const at = rowsAt(p, byHash);
    const row = at.find((r) => !isDone(r)) ?? at[0];
    if (!row) return null;
    const twins = at.filter((r) => r !== row);
    const was = kept.current.get(p.hash);
    const also =
      was && was.length === twins.length && was.every((r, i) => r === twins[i])
        ? was
        : twins;
    kept.current.set(p.hash, also);
    return (
      <SizedPin
        key={`${p.map}-${p.hash}`}
        row={row}
        also={also}
        pin={p}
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
 * setting itself, so a new size redraws each pin once. Otherwise a pin
 * redraws only when its own props change. */
const SizedPin = memo(function SizedPin({
  pin,
  r,
  ...mark
}: React.ComponentProps<typeof CheckPin> & { pin: Pin }) {
  const size = useUi((s) => s.mapPinSize);

  const at = usePlace(pin.hash, pin);

  return (
    <Placed at={at}>
      <CheckPin {...mark} r={r * size} />
    </Placed>
  );
});
