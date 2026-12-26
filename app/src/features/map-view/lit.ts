import type { StoreApi } from "zustand";
import type { Panel } from "@/features/map-view/panel-store";

/** What a row of the card names, for the map to light: a part by its room
 * and key, else a check, a switch or an exit by its hash. Text, so a row
 * drawn again names the same thing. */
export type Lit =
  | `part:${number}:${string}`
  | `check:${string}`
  | `switch:${number}`
  | `exit:${number}`;

/** Lights `lit` on the map of `panel`. */
export const light = (panel: StoreApi<Panel>, lit: Lit) =>
  panel.setState({ lit });

/** Puts `lit` out, unless another has been lit since. */
export function dim(panel: StoreApi<Panel>, lit: Lit) {
  if (panel.getState().lit === lit) panel.setState({ lit: null });
}
