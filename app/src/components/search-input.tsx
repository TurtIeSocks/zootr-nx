import { Search } from "lucide-react";
import { Input, type InputProps } from "@/components/ui/input";

/** Props for {@link SearchInput}: an input's, but `onChange` hears the
 * text, and `label` names the field (and fills an unset placeholder). */
export interface SearchInputProps
  extends Omit<InputProps, "onChange" | "icon" | "aria-label"> {
  label: string;
  onChange: (value: string) => void;
}

/** A text field with a search icon in it and a × that empties it. Layout
 * in its row (`flex-1`, a width) goes in `boxClassName`. */
export function SearchInput({
  label,
  placeholder = label,
  onChange,
  ...props
}: SearchInputProps) {
  return (
    <Input
      icon={<Search />}
      aria-label={label}
      placeholder={placeholder}
      onChange={(e) => onChange(e.target.value)}
      {...props}
    />
  );
}
