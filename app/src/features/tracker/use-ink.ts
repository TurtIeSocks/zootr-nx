import { isLight } from "@/features/tracker/fallback-icons";
import { useItems } from "@/stores/items";

/** Ink for what's drawn straight on the tracker's background: dark on a
 * light one, white on a dark one, whichever contrasts more. */
export function useInk() {
  const light = useItems((s) => isLight(s.options.background));

  return light ? "text-neutral-900" : "text-white";
}
