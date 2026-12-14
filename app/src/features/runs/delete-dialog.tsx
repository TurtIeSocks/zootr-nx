import { BasicDialog, CancelFooter } from "@/components/dialogs";
import { RequestError } from "@/components/request-error";
import { Button } from "@/components/ui/button";
import type { RunDialogProps } from "@/features/runs/run-dialog-props";
import { useBusy, useRun } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { deleteRun } from "@/stores/runs";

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

/** The button that deletes the run. */
function DeleteButton({ row, onClose }: Omit<RunDialogProps, "open">) {
  const busy = useBusy();
  const run = useRun();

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
