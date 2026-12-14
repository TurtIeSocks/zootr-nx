import { useState } from "react";
import type { RunRow } from "@/bindings";
import { BasicDialog, RequestForm } from "@/components/dialogs";
import { Field } from "@/components/field";
import { NativeSelect } from "@/components/native-select";
import type { RunDialogProps } from "@/features/runs/run-dialog-props";
import { RequestProvider } from "@/lib/request-provider";
import { versionOf } from "@/lib/runs";
import { useConfig } from "@/stores/config";
import { updateRun } from "@/stores/runs";

/** Moves a run to another target. */
export function TargetDialog({ row, open, onClose }: RunDialogProps) {
  const options = useTargetsFor(row);

  const { id, name, note, target } = row.run;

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

/** The targets run `row` can move to: any, until it has started. Then only
 * those of its game version, as the backend asks. */
function useTargetsFor(row: RunRow) {
  const targets = useConfig((s) => s.config.targets);

  if (row.state !== "started") return targets;

  const version = versionOf(row, targets);

  return targets.filter((t) => t.release === version);
}
