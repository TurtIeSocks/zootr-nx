import { NameField } from "@/features/runs/name-field";
import { NoteField } from "@/features/runs/note-field";
import type { RunFieldProps } from "@/features/runs/run-field-props";
import { TargetField } from "@/features/runs/target-field";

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
