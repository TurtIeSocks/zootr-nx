import { useState } from "react";
import type { RunRow } from "@/bindings";
import { ArmedButton } from "@/components/armed-button";
import { BasicDialog, CancelFooter, RequestForm } from "@/components/dialogs";
import { Field } from "@/components/field";
import { NativeSelect } from "@/components/native-select";
import { RequestError } from "@/components/request-error";
import { CLOSE_GAME } from "@/lib/config";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { versionOf } from "@/lib/runs";
import { useConfig } from "@/stores/config";
import { rerollRun } from "@/stores/run-play";
import { deleteRun, updateRun } from "@/stores/runs";
import { useSeeds, useTargetRunning } from "@/stores/seeds";

/** Props for {@link RunDialog}. */
interface RunDialogProps {
  row: RunRow;
  open: boolean;
  onClose: () => void;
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

/** Asks twice before a new seed from the same settings, which wipes the
 * run's save and tracker. Not while its game runs. */
export function RerollDialog({ row, open, onClose }: RunDialogProps) {
  const [busy] = useSeeds.usePath("busy");
  const running = useTargetRunning(row.run.target);
  return (
    <BasicDialog
      open={open}
      onClose={onClose}
      title="Reroll"
      description={`A new seed for ${row.run.name}, from the same settings?`}
    >
      <p className="text-[13px] text-ink-muted">
        Its save and tracker are wiped. To keep them, start a new playthrough
        with these settings instead.
        {running && ` ${CLOSE_GAME}.`}
      </p>
      <CancelFooter>
        <ArmedButton
          verb="reroll"
          variant="danger-ghost"
          disabled={busy || running}
          onAct={() => {
            onClose();
            void rerollRun(row.run.id);
          }}
        >
          Reroll
        </ArmedButton>
      </CancelFooter>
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
