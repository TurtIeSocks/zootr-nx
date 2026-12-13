import type { PlandoItem } from "@/bindings";
import { NameField } from "@/components/name-field";
import { levelsTip } from "@/lib/plando";

/** Props for {@link PlandoItemField}. */
interface ItemFieldProps {
  /** The items to pick, by the label each shows (`itemLabels`). */
  items: Map<string, PlandoItem>;
  value: string;
  onChange: (v: string) => void;
  onEnter: () => void;
}

/** The plando's item picker: a progressive line is found by any of its
 * levels, and its suggestion lists them. */
export function PlandoItemField({
  items,
  value,
  onChange,
  onEnter,
}: ItemFieldProps) {
  return (
    <NameField
      label="Item"
      names={[...items.keys()]}
      value={value}
      onChange={onChange}
      onEnter={onEnter}
      also={(n) => items.get(n)?.levels ?? []}
      note={(n) => {
        const item = items.get(n);
        return item && levelsTip(item);
      }}
    />
  );
}
