import { commands } from "@/bindings";
import { Button } from "@/components/ui/button";
import { openGuesses } from "@/features/map-view/guesses";
import {
  closeLinkDrafts,
  coveredIn,
  uncovered,
  waysOf,
} from "@/features/map-view/link-drafts";
import { inTurn, offerUndo, settled } from "@/features/map-view/logic-edits";
import { usePanelStore } from "@/features/map-view/panel-store";
import { useOpenDrafts } from "@/features/map-view/use-open-drafts";
import { useOpenPairs } from "@/features/map-view/use-open-pairs";
import { call } from "@/lib/api";
import { count } from "@/lib/format";
import { useBusy, useRun } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";

/** Saves every draft left as one save. */
export function SaveLinkDrafts({ map }: { map: string }) {
  return (
    <RequestProvider>
      <SaveAll map={map} />
    </RequestProvider>
  );
}

/** How many links there are, and the button that saves them. */
function SaveAll({ map }: { map: string }) {
  const pairs = useOpenPairs(map);

  const links = pairs.flatMap(waysOf).length;

  if (links === 0) return null;

  return (
    <footer className="flex items-center gap-2">
      <span className="mr-auto tabular-nums">{count(links, "link")}</span>
      <SaveButton map={map} />
    </footer>
  );
}

/** Saves the drafts the rest don't cover, as they are now, puts them away,
 * and lists the map's guesses to review. */
function SaveButton({ map }: { map: string }) {
  const open = useOpenDrafts(map);

  const panel = usePanelStore();
  const busy = useBusy();
  const run = useRun();

  const save = async () => {
    const drafts = uncovered(open, await coveredIn(open));
    const links = count(drafts.length, "link");
    const { version } = await inTurn(
      () => call(commands.devSaveDrafts(drafts)),
      `Saving ${links}`,
    );
    closeLinkDrafts();
    offerUndo(panel, `Saved ${links} to review`, version);
    await settled(panel, version);
    openGuesses(map);
  };

  return (
    <Button size="sm" disabled={busy} onClick={() => run(save)}>
      {busy ? "Saving…" : "Save all"}
    </Button>
  );
}
