import { useId } from "react";
import { Field } from "@/components/field";
import { Input } from "@/components/ui/input";
import type { RunFieldProps } from "@/features/runs/run-field-props";
import { nextName, useRuns } from "@/stores/runs";

/** The name, selected when it takes focus so typing replaces it. A blank
 * one shows the next default as its placeholder. */
export function NameField({ draft, onChange }: RunFieldProps) {
  const fallback = useRuns((s) => nextName(s.rows));

  const id = useId();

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
