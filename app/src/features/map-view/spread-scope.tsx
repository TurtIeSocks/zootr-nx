import { type ReactNode, useMemo } from "react";
import type { Area, Pin, StonePin } from "@/bindings";
import { fanOut } from "@/features/map-view/fan";
import type { placeOf } from "@/features/map-view/grottos";
import { STONE_R } from "@/features/map-view/pin-size";
import { useRoomSpots } from "@/features/map-view/rooms";
import { SpreadContext } from "@/features/map-view/use-spread";
import { stoneKey } from "@/lib/checks/stones";
import type { Box, Level } from "@/lib/map/levels";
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
  /** The area shown, none on the world map, with its level and frame:
   * where dev mode's key doors and landmarks draw. */
  area: Area | undefined;
  level: Level;
  frame: Box;
  children: ReactNode;
}

/** Spreads the marks that overlap (check pins, gossip stones, and dev
 * mode's key doors and landmarks) and hands where each stands to the marks
 * under it. The fan uses the radius each is drawn at, so it subscribes to
 * the Checks and Hints sizes; the rooms' spots come at theirs. */
export function SpreadScope({
  shown,
  said,
  place,
  r,
  area,
  level,
  frame,
  children,
}: SpreadScopeProps) {
  const pinSize = useUi((s) => s.mapPinSize);
  const hintSize = useUi((s) => s.mapHintSize);

  const rooms = useRoomSpots(area, level, frame, r);

  // Kept, because it's work over the whole level and the map redraws on a
  // poll: `fanOut` sorts and compares every pin against every other, which
  // is 7 ms at a thousand pins and 18 ms at two thousand.
  const spread = useMemo(
    () =>
      fanOut([
        ...shown.map((p) => {
          const [x, z] = place(p);
          return { hash: p.hash, x, z, r: r * pinSize };
        }),
        ...said.map((p) => {
          const [x, z] = place(p);
          return { hash: stoneKey(p.name), x, z, r: r * STONE_R * hintSize };
        }),
        ...rooms,
      ]),
    [shown, said, place, r, pinSize, hintSize, rooms],
  );

  return <SpreadContext value={spread}>{children}</SpreadContext>;
}
