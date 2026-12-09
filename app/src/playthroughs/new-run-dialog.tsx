import { useState } from "react";
import type { RunKind } from "@/bindings";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Separator } from "@/components/ui/separator";
import { RequestProvider } from "@/lib/request-provider";
import { type RunDraft, useTargetNames } from "@/playthroughs/run-draft";
import { RunFields } from "@/playthroughs/run-fields";
import { SlotFileField } from "@/playthroughs/slot-file-field";
import { useDevTools } from "@/stores/config";
import { createRun, listed, useRuns } from "@/stores/runs";
import { go } from "@/stores/shell";

/** Props for {@link NewRunDialog}. */
interface NewRunDialogProps {
  open: boolean;
  onClose: () => void;
}

/** Asks for a new playthrough's target, name and description, and an optional
 * Archipelago slot file, makes it, and opens its Play page. */
export function NewRunDialog({ open, onClose }: NewRunDialogProps) {
  return (
    <BasicDialog
      open={open}
      onClose={onClose}
      title="New Playthrough"
      description="A seed with its own save."
    >
      <RequestProvider inline>
        <NewRunForm onMade={onClose} />
      </RequestProvider>
    </BasicDialog>
  );
}

/** The dialog's form. The Archipelago section is offered only once there
 * is a run to compare with: the first is Standard. */
function NewRunForm({ onMade }: { onMade: () => void }) {
  const names = useTargetNames();
  const [rows] = useRuns.usePath("rows");
  const devTools = useDevTools();
  const shown = listed(rows, devTools);
  const [draft, setDraft] = useState<RunDraft>({
    target: names[0] ?? "",
    name: "",
    note: "",
  });
  const [file, setFile] = useState("");
  const slot = shown.length > 0 ? file.trim() : "";
  const kind: RunKind = slot
    ? { type: "ap", file: slot }
    : { type: "standard" };
  return (
    <RequestForm
      submit="Create"
      disabled={!draft.target}
      onSubmit={async () => {
        const made = await createRun(
          draft.target,
          draft.name.trim(),
          draft.note.trim(),
          kind,
        );
        onMade();
        go({ tab: "Play", run: made.id });
      }}
    >
      <RunFields
        draft={draft}
        onChange={(patch) => setDraft((d) => ({ ...d, ...patch }))}
      />
      {shown.length > 0 && (
        <>
          <Separator />
          <SlotFileField file={file} onChange={setFile} />
        </>
      )}
    </RequestForm>
  );
}
