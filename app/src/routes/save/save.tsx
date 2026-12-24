import { CircleCheck } from "lucide-react";
import { useEffect } from "react";
import type { SaveEdit } from "@/bindings";
import { Callout } from "@/components/callout";
import { Page, PageHeader } from "@/components/page-header";
import { count } from "@/lib/format";
import { RequestProvider } from "@/lib/request-provider";
import { SaveBar } from "@/routes/save/save-bar";
import { SlotTabs } from "@/routes/save/slot-tabs";
import { SlotsLoader } from "@/routes/save/slots-loader";
import { useShell } from "@/stores/shell";

/** Reads the slot again. */
const reload = () => useShell.setPath("pages.save.version", (v = 0) => v + 1);

/** A save slot's items, status and flags, edited and saved at once. */
export function Save() {
  // The page starts clean each time it opens.
  useEffect(
    () => () => {
      useShell.setPath("pages.save.version", undefined);
      useShell.setPath("pages.save.done", undefined);
    },
    [],
  );

  return (
    <Page wide>
      <PageHeader
        title="Save Editor"
        help="save-editor"
        description="Changes a save you already have: items, hearts and the rest, and any flag. Close the game that plays it first. The old save is kept next to it as a backup."
      />
      <SlotsLoader />
      <Saved />
      <SlotTabs />
      <RequestProvider inline>
        <SaveBar
          onSaved={(edit: SaveEdit) => {
            useShell.setPath("pages.save.done", edit);
            reload();
          }}
          onReload={reload}
        />
      </RequestProvider>
    </Page>
  );
}

/** What the last save changed and where the old file went. Subscribes to
 * it. */
function Saved() {
  const done = useShell((s) => s.pages?.save?.done);

  if (!done) return null;

  return (
    <Callout tone="green" icon={CircleCheck}>
      <details>
        <summary className="cursor-pointer">
          Saved {count(done.log.length, "change")}. Backup at {done.backup}
        </summary>
        <pre className="type-mono mt-2 max-h-60 overflow-auto">
          {done.log.join("\n")}
        </pre>
      </details>
    </Callout>
  );
}
