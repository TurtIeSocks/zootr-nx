import { createContext, type Dispatch, type SetStateAction, use } from "react";
import type { Overlay } from "@/bindings";
import { useDraft } from "@/stores/draft";

/** The mods as last dropped or switched, until their save settles. */
export interface Shown {
  shown: Overlay[] | null;
  setShown: Dispatch<SetStateAction<Overlay[] | null>>;
}

/** The list the load order shows in the draft's stead while it saves, so a
 * row doesn't jump back meanwhile. */
export const ShownContext = createContext<Shown>({
  shown: null,
  setShown: () => {},
});

/** The mods as the load order shows them: the one just dropped or
 * switched while its save runs, else the draft's. */
export function useMods() {
  const saved = useDraft((s) => s.config.overlays);

  return use(ShownContext).shown ?? saved;
}
