import { Field } from "@/components/field";
import { NativeSelect } from "@/components/native-select";
import { PathInput } from "@/components/path-input";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import type { DraftField } from "@/features/targets/targets-draft";

/** Props for {@link TargetField}. */
interface TargetFieldProps {
  id: string;
  field: DraftField;
  value: string;
  /** Replaces the hint while set. */
  warn?: string;
  onChange: (value: string) => void;
}

/** A labelled field: a choice, a path with Browse, the settings lines, or
 * a line of text. */
export function TargetField({
  id,
  field,
  value,
  warn,
  onChange,
}: TargetFieldProps) {
  const { key, label, help, hint, pick, multiline, choices } = field;

  return (
    <Field id={id} label={label} help={help} hint={hint} warn={warn}>
      {choices ? (
        <NativeSelect
          id={id}
          value={value}
          onChange={(e) => onChange(e.target.value)}
        >
          {choices.map((c) => (
            <option key={c.value} value={c.value}>
              {c.label}
            </option>
          ))}
        </NativeSelect>
      ) : pick ? (
        <PathInput id={id} pick={pick} value={value} onChange={onChange} />
      ) : multiline ? (
        <Textarea
          id={id}
          className="type-mono"
          value={value}
          onChange={(e) => onChange(e.target.value)}
        />
      ) : (
        <Input
          id={id}
          className={key === "name" ? "" : "type-mono"}
          value={value}
          onChange={(e) => onChange(e.target.value)}
        />
      )}
    </Field>
  );
}
