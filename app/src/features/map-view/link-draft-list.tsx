import { LinkDraftRow } from "@/features/map-view/link-draft-row";
import { waysOf } from "@/features/map-view/link-drafts";
import { useOpenDrafts } from "@/features/map-view/use-open-drafts";
import { useOpenPairs } from "@/features/map-view/use-open-pairs";
import { useShell } from "@/stores/shell";

/** Every draft, one row for the two ways where they ask the same. */
export function LinkDraftList({ map }: { map: string }) {
  const found = useShell((s) => s.pages?.linkDrafts?.found !== undefined);

  const pairs = useOpenPairs(map);

  if (!found) return null;

  if (pairs.length === 0)
    return (
      <p className="text-ink-muted text-xs">
        No links to draft: the map's own take Link everywhere he gets
      </p>
    );

  return (
    <>
      <ul aria-label="Drafts" className="-mx-1 min-h-0 overflow-y-auto">
        {pairs.map((pair) => (
          <LinkDraftRow key={pair.key} map={map} pair={pair} />
        ))}
      </ul>
      <LeftOut map={map} shown={pairs.flatMap(waysOf).length} />
    </>
  );
}

/** Props for {@link LeftOut}. */
interface LeftOutProps {
  map: string;
  /** How many links are listed. */
  shown: number;
}

/** How many drafts aren't listed, and why. */
function LeftOut({ map, shown }: LeftOutProps) {
  const more = useOpenDrafts(map).length - shown;

  if (more <= 0) return null;

  return (
    <p className="text-ink-faint text-xs">
      {more} more left out: Link gets there by the ones here already
    </p>
  );
}
