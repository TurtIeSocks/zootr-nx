import { linesOf, without } from "@/features/map-view/link-drafts";
import { useOpenDrafts } from "@/features/map-view/use-open-drafts";
import type { DraftLine } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** The drafts on `map` still worth saving, those the rest cover left out. */
export function useOpenLines(map: string): DraftLine[] {
  const covered = useShell((s) => s.pages?.linkDrafts?.covered);

  return linesOf(without(useOpenDrafts(map), covered));
}
