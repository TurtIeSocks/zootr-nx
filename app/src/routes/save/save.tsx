import { CircleCheck } from "lucide-react";
import { useState } from "react";
import type { SaveEdit } from "@/bindings";
import { Callout } from "@/components/callout";
import { Page, PageHeader } from "@/components/page-header";
import { count } from "@/lib/format";
import { RequestProvider } from "@/lib/request-provider";
import { SaveBar } from "@/routes/save/save-bar";
import { SlotTabs } from "@/routes/save/slot-tabs";
import { SlotsLoader } from "@/routes/save/slots-loader";

/** A save slot's items, status and flags, edited and saved at once. */
export function Save() {
  // biome-ignore lint/plugin: the save bar writes it through a reload, and the slots and the tabs both read it, siblings that meet here
  const [version, setVersion] = useState(0);

  // biome-ignore lint/plugin: the save bar writes it when a save lands, and the note above the tabs reads it, siblings that meet here
  const [done, setDone] = useState<SaveEdit>();

  const reload = () => setVersion((v) => v + 1);

  return (
    <Page wide>
      <PageHeader
        title="Save Editor"
        help="save-editor"
        description="Changes a save you already have: items, hearts and the rest, and any flag. Close the game first. The old save is kept next to it as a backup."
      />
      <SlotsLoader version={version} />
      {done && <Saved done={done} />}
      <SlotTabs version={version} />
      <RequestProvider inline>
        <SaveBar
          onSaved={(edit) => {
            setDone(edit);
            reload();
          }}
          onReload={reload}
        />
      </RequestProvider>
    </Page>
  );
}

/** What the last save changed and where the old file went. */
function Saved({ done }: { done: SaveEdit }) {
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
