import { useMemo } from "react";
import { type Arrow, arrowsOf } from "@/lib/map/chain";
import { useBench } from "@/stores/bench";
import { useChecks } from "@/stores/checks";

/** The arrows the Dev map draws: with Everything on, what opened the round
 * the slider lights next, else the picked check's chain. Kept, because the
 * map draws on every pan and zoom, and what's made of the arrows is work
 * over all of them. */
export function useArrows(): Arrow[] {
  const everything = useBench((s) => s.everything);
  const chain = useBench((s) => s.chain);
  const round = useBench((s) => s.round);
  const picked = useChecks((s) => s.picked);

  return useMemo(
    () => arrowsOf(everything ? round : chain, picked),
    [everything, chain, round, picked],
  );
}
