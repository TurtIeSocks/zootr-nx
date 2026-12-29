import { LinkDraftRow } from "@/features/map-view/link-draft-row";
import { sizeOf } from "@/features/map-view/link-drafts";
import { useOpenDrafts } from "@/features/map-view/use-open-drafts";
import { useOpenLines } from "@/features/map-view/use-open-lines";
import { useShell } from "@/stores/shell";

/** Every draft, one row for the two ways where they ask the same. */
export function LinkDraftList({ map }: { map: string }) {
  const found = useShell((s) => s.pages?.linkDrafts?.found !== undefined);

  const lines = useOpenLines(map);

  if (!found) return null;

  if (lines.length === 0)
    return (
      <p className="text-ink-muted text-xs">
        Nothing to draft: the map's own links take Link everywhere he gets
      </p>
    );

  return (
    <>
      <ul aria-label="Drafts" className="-mx-1 min-h-0 overflow-y-auto">
        {lines.map((line) => (
          <LinkDraftRow key={line.key} map={map} line={line} />
        ))}
      </ul>
      <LeftOut map={map} shown={lines.flatMap((l) => l.keys).length} />
    </>
  );
}

/** Props for {@link LeftOut}. */
interface LeftOutProps {
  map: string;
  /** How many drafts are listed. */
  shown: number;
}

/** How many drafts aren't listed, and why. */
function LeftOut({ map, shown }: LeftOutProps) {
  const more = sizeOf(useOpenDrafts(map)) - shown;

  if (more <= 0) return null;

  return (
    <p className="text-ink-faint text-xs">
      {more} more left out: Link gets there by the ones here already
    </p>
  );
}
