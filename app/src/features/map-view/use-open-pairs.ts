import { pairsOf, uncovered } from "@/features/map-view/link-drafts";
import { useOpenDrafts } from "@/features/map-view/use-open-drafts";
import type { LinkPair } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** The drafts on `map` still worth saving, those the rest cover left out. */
export function useOpenPairs(map: string): LinkPair[] {
  const covered = useShell((s) => s.pages?.linkDrafts?.covered);

  return pairsOf(uncovered(useOpenDrafts(map), covered));
}
