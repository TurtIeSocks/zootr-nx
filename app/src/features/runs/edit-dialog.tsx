import { useState } from "react";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { NameField } from "@/features/runs/name-field";
import { NoteField } from "@/features/runs/note-field";
import type { RunDialogProps } from "@/features/runs/run-dialog-props";
import type { RunDraft } from "@/features/runs/run-draft";
import { RequestProvider } from "@/lib/request-provider";
import { updateRun } from "@/stores/runs";

/** Changes a run's name and description. */
export function EditDialog({ row, open, onClose }: RunDialogProps) {
  const { id, name, note, target } = row.run;

  const [draft, setDraft] = useState<RunDraft>({
    target,
    name,
    note: note ?? "",
  });

  const change = (patch: Partial<RunDraft>) =>
    setDraft((d) => ({ ...d, ...patch }));

  return (
    <BasicDialog
      open={open}
      onClose={onClose}
      title="Edit"
      description="Its name and description"
    >
      <RequestProvider inline>
        <RequestForm
          disabled={!draft.name.trim()}
          onSubmit={async () => {
            await updateRun(id, draft.name.trim(), draft.note.trim(), target);
            onClose();
          }}
        >
          <NameField draft={draft} onChange={change} />
          <NoteField draft={draft} onChange={change} />
        </RequestForm>
      </RequestProvider>
    </BasicDialog>
  );
}
