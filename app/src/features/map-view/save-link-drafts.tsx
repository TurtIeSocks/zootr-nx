import { commands } from "@/bindings";
import { Button } from "@/components/ui/button";
import { openGuesses } from "@/features/map-view/guesses";
import {
  closeLinkDrafts,
  coveredIn,
  linesOf,
  without,
} from "@/features/map-view/link-drafts";
import { inTurn, offerUndo, settled } from "@/features/map-view/logic-edits";
import { usePanelStore } from "@/features/map-view/panel-store";
import { useOpenDrafts } from "@/features/map-view/use-open-drafts";
import { useOpenLines } from "@/features/map-view/use-open-lines";
import { call } from "@/lib/api";
import { count } from "@/lib/format";
import { useBusy, useRun } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import type { DraftLine } from "@/stores/moments-pages";

/** Saves every draft left as one save. */
export function SaveLinkDrafts({ map }: { map: string }) {
  return (
    <RequestProvider>
      <SaveAll map={map} />
    </RequestProvider>
  );
}

/** How many links and checks `lines` stand for, in words: "3 links and 1
 * check". */
function said(lines: DraftLine[]) {
  const checks = lines.filter((l) => l.via === null).length;
  const links = lines.flatMap((l) => l.keys).length - checks;
  const some = (n: number, what: string) => (n > 0 ? [count(n, what)] : []);
  return [...some(links, "link"), ...some(checks, "check")].join(" and ");
}

/** What there is to save, and the button that saves it. */
function SaveAll({ map }: { map: string }) {
  const lines = useOpenLines(map);

  if (lines.length === 0) return null;

  return (
    <footer className="flex items-center gap-2">
      <span className="mr-auto tabular-nums">{said(lines)}</span>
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
    const drafts = without(open, await coveredIn(open));
    const all = said(linesOf(drafts));
    const { version } = await inTurn(
      () => call(commands.devSaveDrafts(drafts)),
      `Saving ${all}`,
    );
    closeLinkDrafts();
    offerUndo(panel, `Saved ${all} to review`, version);
    await settled(panel, version);
    openGuesses(map);
  };

  return (
    <Button size="sm" disabled={busy} onClick={() => run(save)}>
      {busy ? "Saving…" : "Save all"}
    </Button>
  );
}
