import { X } from "lucide-react";
import { useEffect } from "react";
import { Button } from "@/components/ui/button";
import { POPOVER_SURFACE } from "@/components/ui/popover";
import { CoverLinkDrafts } from "@/features/map-view/cover-link-drafts";
import { CutOffExits } from "@/features/map-view/cut-off-exits";
import { FindLinkDrafts } from "@/features/map-view/find-link-drafts";
import { LinkDraftList } from "@/features/map-view/link-draft-list";
import { closeLinkDrafts } from "@/features/map-view/link-drafts";
import { useLevelMap } from "@/features/map-view/rooms-data";
import { SaveLinkDrafts } from "@/features/map-view/save-link-drafts";
import { usePutAway } from "@/features/map-view/use-put-away";
import { cn } from "@/lib/utils";
import { useShell } from "@/stores/shell";

/** The link drafts' card, beside the tools while they're out. */
export function LinkDraftsCard() {
  const map = useShell((s) => s.pages?.linkDrafts?.map);

  if (!map) return null;

  return <OpenCard map={map} />;
}

/** The card, which Escape or another map closes. */
function OpenCard({ map }: { map: string }) {
  const shown = useLevelMap();

  usePutAway(closeLinkDrafts);

  useEffect(() => {
    if (shown !== map) closeLinkDrafts();
  }, [shown, map]);

  return (
    <section
      aria-label="Draft links"
      className={cn(
        POPOVER_SURFACE,
        "flex max-h-[min(40rem,65vh)] flex-col gap-3 text-[13px]",
      )}
    >
      <header className="flex items-center gap-2">
        <h2 className="font-medium">Draft links</h2>
        <Button
          size="icon-sm"
          variant="ghost"
          className="-my-1.5 -mr-1 ml-auto size-6"
          aria-label="Put the drafts away"
          onClick={closeLinkDrafts}
        >
          <X />
        </Button>
      </header>
      <p className="text-ink-faint text-xs">
        Finds how Link gets between zones that have no link yet, and the checks
        he fetches from afar. Saved ones stay marked as guesses until you review
        them
      </p>
      <FindLinkDrafts />
      <CoverLinkDrafts map={map} />
      <LinkDraftList map={map} />
      <CutOffExits map={map} />
      <SaveLinkDrafts map={map} />
    </section>
  );
}
