import { type PanelState, usePanel } from "@/features/map-view/panel-store";
import { useMode } from "@/features/map-view/use-follow";
import { linkOn } from "@/lib/map/follow";
import type { Band } from "./mesh";

/** How far over and under Link the floor he's on still goes, in m. */
const OVER = 3;
const UNDER = 1;

/** How high Link is on the floor shown, to a metre: none where it isn't
 * his. */
const height = ({ state, level, here }: PanelState) =>
  here && linkOn(state, level, here)
    ? Math.round(here.at[1] ?? Number.NaN)
    : Number.NaN;

/** How high the floor shown goes. The game keeps Link on his room's own
 * floors however high he climbs in it, so his reaches him while Follow's
 * on. */
export function useTop({ high }: Band) {
  const start = usePanel((s) => s.mode);
  const on = useMode(start) !== "off";

  // Only past its end, or each metre he climbs would draw it again.
  return usePanel((s) =>
    on && high !== undefined && height(s) > high ? height(s) + OVER : high,
  );
}

/** How low the floor shown goes, as {@link useTop}. */
export function useBase({ low }: Band) {
  const start = usePanel((s) => s.mode);
  const on = useMode(start) !== "off";

  return usePanel((s) =>
    on && low !== undefined && height(s) < low ? height(s) - UNDER : low,
  );
}
