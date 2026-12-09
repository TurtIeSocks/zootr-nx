import { useId } from "react";
import { Field } from "@/components/field";
import { NativeSelect } from "@/components/native-select";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { type RunDraft, useTargetNames } from "@/playthroughs/run-draft";
import { nextName, useRuns } from "@/stores/runs";

/** Props for {@link RunFields}. */
interface RunFieldsProps {
  draft: RunDraft;
  onChange: (patch: Partial<RunDraft>) => void;
}

/** The target, name and description a playthrough is made from: the New
 * Playthrough dialog's fields, and the first run's. */
export function RunFields({ draft, onChange }: RunFieldsProps) {
  const id = useId();
  const names = useTargetNames();
  const [rows] = useRuns.usePath("rows");
  return (
    <>
      <Field
        id={`${id}-target`}
        label="Target"
        hint={
          names.length === 0 ? "Add a target in Settings first." : undefined
        }
      >
        <NativeSelect
          id={`${id}-target`}
          value={draft.target}
          onChange={(e) => onChange({ target: e.target.value })}
        >
          {names.map((n) => (
            <option key={n} value={n}>
              {n}
            </option>
          ))}
        </NativeSelect>
      </Field>
      <Field id={`${id}-name`} label="Name">
        <Input
          id={`${id}-name`}
          clearable={false}
          autoFocus
          placeholder={nextName(rows)}
          value={draft.name}
          onChange={(e) => onChange({ name: e.target.value })}
        />
      </Field>
      <Field id={`${id}-note`} label="Description">
        <Textarea
          id={`${id}-note`}
          value={draft.note}
          onChange={(e) => onChange({ note: e.target.value })}
        />
      </Field>
    </>
  );
}
