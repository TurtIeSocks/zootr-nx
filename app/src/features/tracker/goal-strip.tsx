import type { Gate } from "@/bindings";
import { GoalRow } from "@/features/tracker/goal-row";

/** The gates in the strip's order. */
const GATES: Gate[] = ["Bridge", "GanonsBossKey", "Win"];

/** Each gate's goal above the grid, as both windows draw it. A gate that
 * waits on no goal draws nothing. */
export function GoalStrip() {
  return GATES.map((gate) => <GoalRow key={gate} gate={gate} />);
}
