import { useId } from "react";
import { Field } from "@/components/field";
import { NativeSelect } from "@/components/native-select";

/** What each of `names` offers, with its count of changes. */
export function Pick({
  label,
  value,
  onChange,
  options,
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  options: { value: string; text: string }[];
}) {
  const id = useId();

  return (
    <Field id={id} label={label}>
      <NativeSelect
        id={id}
        value={value}
        onChange={(e) => onChange(e.target.value)}
      >
        {options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.text}
          </option>
        ))}
      </NativeSelect>
    </Field>
  );
}
