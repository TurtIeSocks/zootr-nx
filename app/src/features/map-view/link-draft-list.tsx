import { LinkDraftRow } from "@/features/map-view/link-draft-row";
import { useOpenPairs } from "@/features/map-view/use-open-pairs";
import { useShell } from "@/stores/shell";

/** Every draft, one row for the two ways where they ask the same. */
export function LinkDraftList({ map }: { map: string }) {
  const found = useShell((s) => s.pages?.linkDrafts?.pairs !== undefined);

  const pairs = useOpenPairs(map);

  if (!found) return null;

  if (pairs.length === 0)
    return (
      <p className="text-ink-muted text-xs">
        No links to draft: every two zones Link gets between have one
      </p>
    );

  return (
    <ul aria-label="Drafts" className="-mx-1 min-h-0 overflow-y-auto">
      {pairs.map((pair) => (
        <LinkDraftRow key={pair.key} map={map} pair={pair} />
      ))}
    </ul>
  );
}
