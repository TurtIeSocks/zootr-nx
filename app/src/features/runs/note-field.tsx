import { useId } from "react";
import { Field } from "@/components/field";
import { Textarea } from "@/components/ui/textarea";
import type { RunFieldProps } from "@/features/runs/run-field-props";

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
