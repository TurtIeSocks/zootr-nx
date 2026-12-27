import type { MapState, Pin, Row } from "@/bindings";
import { usePanelStore } from "@/features/map-view/panel-store";
import { rowsOf } from "@/features/map-view/pin-rows";
import { type Box, type Level, pinsOn } from "@/lib/map/levels";

/** What a shift press on the map takes a dragged box to: the handler
 * that gets the box, or none where a shift drag moves the map as any drag
 * does. */
export type BoxPick = () => ((box: Box) => void) | null;

/** What's on the map. */
interface Shown {
  state: MapState;
  /** The rows the filter keeps. */
  rows: Row[];
  level: Level;
}

/** In dev mode a shift drag selects the checks of every pin in its box, of
 * the pins shown when it ends: those `within` keeps. */
export function useBoxPick(
  { state, rows, level }: Shown,
  within: (box: Box, pins: Pin[]) => Pin[],
): BoxPick {
  const store = usePanelStore();

  return () => {
    if (!store.getState().dev.on) return null;
    const byHash = new Map(rows.map((r) => [r.spot.hash, r]));
    return (box) =>
      store.getState().select(
        rowsOf(within(box, pinsOn(state, level)), byHash).map(
          (r) => r.spot.hash,
        ),
        true,
      );
  };
}
