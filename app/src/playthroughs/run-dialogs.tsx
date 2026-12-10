import { useState } from "react";
import type { RunRow } from "@/bindings";
import { BasicDialog, CancelFooter, RequestForm } from "@/components/dialogs";
import { Field } from "@/components/field";
import { NativeSelect } from "@/components/native-select";
import { RequestError } from "@/components/request-error";
import { Button } from "@/components/ui/button";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { versionOf } from "@/lib/runs";
import type { RunDraft } from "@/playthroughs/run-draft";
import { NameField, NoteField } from "@/playthroughs/run-fields";
import { useConfig } from "@/stores/config";
import { deleteRun, updateRun } from "@/stores/runs";

/** Props for {@link RunDialog}. */
interface RunDialogProps {
  row: RunRow;
  open: boolean;
  onClose: () => void;
}

/** The button that deletes the run. */
function DeleteButton({ row, onClose }: Omit<RunDialogProps, "open">) {
  const { busy, run } = useRequest();
  return (
    <Button
      variant="destructive"
      disabled={busy}
      onClick={() =>
        run(async () => {
          await deleteRun(row.run.id);
          onClose();
        })
      }
    >
      Delete
    </Button>
  );
}

/** Asks before deleting a run with its save. The dialog is the one ask. */
export function DeleteDialog({ row, open, onClose }: RunDialogProps) {
  return (
    <BasicDialog
      open={open}
      onClose={onClose}
      title="Delete Playthrough"
      description={`Delete ${row.run.name} and its save?`}
    >
      <RequestProvider inline>
        <p className="text-[13px] text-ink-muted">
          Its seed, its save and its tracker go with it. This can't be undone.
        </p>
        <RequestError />
        <CancelFooter>
          <DeleteButton row={row} onClose={onClose} />
        </CancelFooter>
      </RequestProvider>
    </BasicDialog>
  );
}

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

/** The targets run `row` can move to: any, until it has started. Then only
 * those of its game version, as the backend asks. */
function useTargetsFor(row: RunRow) {
  const [targets] = useConfig.usePath("config.targets");
  if (row.state !== "started") return targets;
  const version = versionOf(row, targets);
  return targets.filter((t) => t.release === version);
}

/** Moves a run to another target. */
export function TargetDialog({ row, open, onClose }: RunDialogProps) {
  const { id, name, note, target } = row.run;
  const options = useTargetsFor(row);
  const [picked, setPicked] = useState(target);
  return (
    <BasicDialog
      open={open}
      onClose={onClose}
      title="Change Target"
      description={`Where ${name} plays`}
    >
      <RequestProvider inline>
        <RequestForm
          disabled={picked === target}
          onSubmit={async () => {
            await updateRun(id, name, note ?? "", picked);
            onClose();
          }}
        >
          <Field
            id={`${id}-target`}
            label="Target"
            hint={
              row.state === "started"
                ? "A started run moves only to a target of its game version."
                : undefined
            }
          >
            <NativeSelect
              id={`${id}-target`}
              value={picked}
              onChange={(e) => setPicked(e.target.value)}
            >
              {options.map((t) => (
                <option key={t.name} value={t.name}>
                  {t.name}
                </option>
              ))}
            </NativeSelect>
          </Field>
        </RequestForm>
      </RequestProvider>
    </BasicDialog>
  );
}
