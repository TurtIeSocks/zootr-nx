import { useId } from "react";
import { Field } from "@/components/field";
import { NativeSelect } from "@/components/native-select";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { type RunDraft, useTargetNames } from "@/features/runs/run-draft";
import { nextName, useRuns } from "@/stores/runs";

/** Props shared by the fields: the draft they edit. */
interface RunFieldProps {
  draft: RunDraft;
  onChange: (patch: Partial<RunDraft>) => void;
}

/** The target a playthrough plays on, the last one used first. */
export function TargetField({
  draft,
  onChange,
  label = "Target",
}: RunFieldProps & { label?: string }) {
  const id = useId();
  const names = useTargetNames();
  return (
    <Field
      id={id}
      label={label}
      hint={names.length === 0 ? "Add a target in Settings first." : undefined}
    >
      <NativeSelect
        id={id}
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
  );
}

/** The name, selected when it takes focus so typing replaces it. A blank
 * one shows the next default as its placeholder. */
export function NameField({ draft, onChange }: RunFieldProps) {
  const id = useId();
  const fallback = useRuns((s) => nextName(s.rows));
  return (
    <Field id={id} label="Name">
      <Input
        id={id}
        clearable={false}
        autoFocus
        placeholder={fallback}
        value={draft.name}
        onFocus={(e) => e.target.select()}
        onChange={(e) => onChange({ name: e.target.value })}
      />
    </Field>
  );
}

/** The description. */
export function NoteField({ draft, onChange }: RunFieldProps) {
  const id = useId();
  return (
    <Field id={id} label="Description">
      <Textarea
        id={id}
        value={draft.note}
        onChange={(e) => onChange({ note: e.target.value })}
      />
    </Field>
  );
}

/** The target, name and description a playthrough is made from: the first
 * run's fields. */
export function RunFields(props: RunFieldProps) {
  return (
    <>
      <TargetField {...props} />
      <NameField {...props} />
      <NoteField {...props} />
    </>
  );
}
