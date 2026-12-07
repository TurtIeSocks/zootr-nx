import { useEffect } from "react";
import { useItems } from "@/stores/items";
import { useUi } from "@/stores/ui";

/** Paints the tracker's background on a pop out's body, which shows only
 * when the pop out's look is Transparent: then the body carries it for the
 * whole window. True while it does, so the tiles' own box paints none: two
 * layers of a see-through color would stack into a deeper one. */
export function useWindowBackground(): boolean {
  const [ready] = useItems.usePath("loaded");
  const [background] = useItems.usePath("options.background");
  const [look] = useUi.usePath("pop.look.background");

  useEffect(() => {
    if (ready) document.body.style.background = background;
  }, [ready, background]);

  return look === "transparent";
}
