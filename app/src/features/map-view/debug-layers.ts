import { usePanel } from "@/features/map-view/panel-store";
import { type Ui, useUi } from "@/stores/ui";

/** The Debug menu's layers, by their keys in the view state. */
export type DebugLayer = Extract<
  keyof Ui,
  | "mapGameRooms"
  | "mapDoors"
  | "mapFloorZones"
  | "mapLandmarks"
  | "mapObjects"
  | "mapZones"
  | "mapLinks"
  | "mapDerived"
  | "mapHooks"
  | "mapSigns"
>;

/** Turns the Zones layer on, for a tool that draws or edits them. */
export const showZones = () => useUi.setPath("mapZones", true);

/** Whether `layer` draws: its box is on, and debug is. Never on the
 * minimap, which has no menu to turn it off by. */
export function useDebugLayer(layer: DebugLayer): boolean {
  const on = useUi((s) => s[layer]);

  const debug = usePanel((s) => s.dev.on && !s.bare);

  return on && debug;
}
