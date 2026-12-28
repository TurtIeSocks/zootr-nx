import { commands, type DevLinkDraft } from "@/bindings";
import { Button } from "@/components/ui/button";
import { closeLinkDrafts } from "@/features/map-view/link-drafts";
import { inTurn, offerUndo, settled } from "@/features/map-view/logic-edits";
import { usePanelStore } from "@/features/map-view/panel-store";
import { useOpenPairs } from "@/features/map-view/use-open-pairs";
import { call } from "@/lib/api";
import { count } from "@/lib/format";
import { useBusy, useRun } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { useUi } from "@/stores/ui";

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

  const drafts = pairs.flatMap((p) => (p.back ? [p.there, p.back] : [p.there]));

  if (drafts.length === 0) return null;

  return (
    <footer className="flex items-center gap-2">
      <span className="mr-auto tabular-nums">
        {count(drafts.length, "link")}
      </span>
      <SaveButton drafts={drafts} />
    </footer>
  );
}

/** Saves `drafts`, and puts them away. */
function SaveButton({ drafts }: { drafts: DevLinkDraft[] }) {
  const panel = usePanelStore();
  const busy = useBusy();
  const run = useRun();

  const links = count(drafts.length, "link");

  const save = async () => {
    const { version } = await inTurn(
      () => call(commands.devSaveDrafts(drafts)),
      `Saving ${links}`,
    );
    closeLinkDrafts();
    useUi.setPath("mapLinks", true);
    useUi.setPath("mapDerived", true);
    offerUndo(panel, `Saved ${links} to review`, version);
    await settled(panel, version);
  };

  return (
    <Button size="sm" disabled={busy} onClick={() => run(save)}>
      {busy ? "Saving…" : "Save all"}
    </Button>
  );
}
