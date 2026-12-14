import { createContext } from "react";
import type { checkLabels, itemLabels } from "@/lib/plando";

/** The checks and items the add row picks by, each under the label its
 * picker shows. */
export interface PlandoLabels {
  checks: ReturnType<typeof checkLabels>;
  items: ReturnType<typeof itemLabels>;
}

/** The add row's labels, built once for the parts of the row. */
export const PlandoLabelsContext = createContext<PlandoLabels>({
  checks: new Map(),
  items: new Map(),
});
