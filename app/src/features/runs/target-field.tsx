import { useId } from "react";
import { Field } from "@/components/field";
import { NativeSelect } from "@/components/native-select";
import { useTargetNames } from "@/features/runs/run-draft";
import type { RunFieldProps } from "@/features/runs/run-field-props";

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
