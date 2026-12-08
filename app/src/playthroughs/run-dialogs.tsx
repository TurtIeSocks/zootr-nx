import type { RunRow } from "@/bindings";
import { ArmedButton } from "@/components/armed-button";
import { BasicDialog, CancelFooter } from "@/components/dialogs";
import { RequestError } from "@/components/request-error";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { NameDialog } from "@/play/label-dialog";
import { deleteRun, updateRun } from "@/stores/runs";

/** Props for {@link RunDialog}. */
interface RunDialogProps {
  row: RunRow;
  open: boolean;
  onClose: () => void;
}

/** Renames a run and sets its note. */
export function RenameDialog({ row, open, onClose }: RunDialogProps) {
  const { id, name, note, target } = row.run;
  return (
    <NameDialog
      open={open}
      onClose={onClose}
      heading="Rename Playthrough"
      description={`${name} on ${target}`}
      formKey={id}
      label={{ name, note }}
      onSave={({ name, note }) => updateRun(id, name ?? "", note ?? "", target)}
    />
  );
}

/** The button that deletes the run, on its second click. */
function DeleteButton({ row, onClose }: Omit<RunDialogProps, "open">) {
  const { busy, run } = useRequest();
  return (
    <ArmedButton
      verb="delete"
      variant="danger-ghost"
      disabled={busy}
      onAct={() =>
        run(async () => {
          await deleteRun(row.run.id);
          onClose();
        })
      }
    >
      Delete
    </ArmedButton>
  );
}

/** Asks twice before deleting a run with its save. */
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
