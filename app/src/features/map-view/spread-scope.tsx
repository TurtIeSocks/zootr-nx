import { type ReactNode, useMemo } from "react";
import type { Pin, StonePin } from "@/bindings";
import { fanOut } from "@/features/map-view/fan";
import type { placeOf } from "@/features/map-view/grottos";
import { SpreadContext } from "@/features/map-view/use-spread";
import { stoneKey } from "@/lib/checks/stones";
import { useUi } from "@/stores/ui";

/** Props for {@link SpreadScope}. */
interface SpreadScopeProps {
  /** The check pins drawn. */
  shown: Pin[];
  /** The gossip stones' pins drawn. */
  said: StonePin[];
  /** Where a pin stands before it's spread. */
  place: ReturnType<typeof placeOf>;
  /** A pin's radius at the size setting's 1. */
  r: number;
  children: ReactNode;
}

/** Spreads the pins that overlap and hands where each stands to the marks
 * under it. Only the check pins ride the size setting, and the fan uses the
 * radius they're drawn at, so it subscribes to that setting. */
export function SpreadScope({
  shown,
  said,
  place,
  r,
  children,
}: SpreadScopeProps) {
  const pinSize = useUi((s) => s.mapPinSize);

  // Kept, because it's work over the whole level and the map redraws on a
  // poll: `fanOut` sorts and compares every pin against every other, which
  // is 7 ms at a thousand pins and 18 ms at two thousand.
  const spread = useMemo(
    () =>
      fanOut(
        [
          ...shown.map((p) => ({ hash: p.hash, at: place(p) })),
          ...said
            .filter((p) => p.grotto)
            .map((p) => ({ hash: stoneKey(p.name), at: place(p) })),
        ].map(({ hash, at: [x, z] }) => ({ hash, x, z })),
        r * pinSize,
      ),
    [shown, said, place, r, pinSize],
  );

  return <SpreadContext value={spread}>{children}</SpreadContext>;
}
