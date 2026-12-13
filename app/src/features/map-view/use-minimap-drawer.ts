import { useEffect } from "react";
import { commands, type DrawerCard, events } from "@/bindings";
import { listening } from "@/features/window-frame";

/** How wide the drawer is: a card and its margin, in logical pixels. */
export const WIDTH = 400;

/** How long the card takes to slide, in ms. */
export const SLIDE = 200;

/** Keeps the minimap's drawer showing `hash`'s card, or shut with none,
 * and calls `shut` when the drawer is closed from its own side. */
export function useMinimapDrawer(
  on: boolean,
  hash: string | null,
  shut: () => void,
) {
  useEffect(() => {
    if (on) void commands.minimapDrawer(hash, WIDTH);
  }, [on, hash]);
  // The minimap gone shuts its drawer.
  useEffect(() => {
    if (!on) return;
    return () => void commands.minimapDrawer(null, WIDTH);
  }, [on]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: listens once; `shut` only clears the minimap's own pick.
  useEffect(() => {
    if (!on) return;
    return listening(
      (cb) => events.drawerCard.listen(cb),
      ({ hash }: DrawerCard) => {
        if (!hash) shut();
      },
    );
  }, [on]);
}
