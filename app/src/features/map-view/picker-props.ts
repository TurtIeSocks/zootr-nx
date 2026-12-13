import type { MapState } from "@/bindings";
import type { Level } from "@/lib/map/levels";

/** Props for the floor and age pickers. */
export interface PickerProps {
  state: MapState;
  level: Level;
  onLevel: (level: Level) => void;
}
