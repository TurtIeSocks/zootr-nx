import { cn } from "@/lib/utils";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "./select";

/** An option {@link OptionSelect} offers: `Segmented`'s, with a string id,
 * since a select's value is a string. */
interface StringOption {
  id: string;
  label: string;
  /** This one option can't be picked. */
  disabled?: boolean;
}

/** Props for {@link OptionSelect}. */
interface OptionSelectProps<T extends StringOption> {
  options: readonly T[];
  value: T["id"] | undefined;
  onValueChange: (id: T["id"]) => void;
  /** Stretch to the container. */
  full?: boolean;
  /** No option can be picked. */
  disabled?: boolean;
  "aria-label"?: string;
  className?: string;
}

/** `Segmented`'s options as a dropdown: the same props, for a pick that
 * shouldn't take a row of buttons. */
export function OptionSelect<T extends StringOption>({
  options,
  value,
  onValueChange,
  full,
  disabled,
  "aria-label": label,
  className,
}: OptionSelectProps<T>) {
  return (
    <Select
      value={value}
      disabled={disabled}
      onValueChange={(id) => onValueChange(id as T["id"])}
    >
      <SelectTrigger
        aria-label={label}
        className={cn(full && "w-full", className)}
      >
        <SelectValue />
      </SelectTrigger>
      <SelectContent align="start">
        {options.map((o) => (
          <SelectItem key={o.id} value={o.id} disabled={o.disabled}>
            {o.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
