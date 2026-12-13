import { Search } from "lucide-react";
import React from "react";
import { Input, type InputProps } from "@/components/ui/input";

/** Props for {@link SearchInput}: an input's, but `onChange` hears the
 * text, and `label` names the field (and fills an unset placeholder). */
export interface SearchInputProps
  extends Omit<InputProps, "onChange" | "icon" | "aria-label"> {
  label: string;
  onChange: (value: string) => void;
}

const icon = <Search />;

/** A text field with a search icon in it and a × that empties it. Layout
 * in its row (`flex-1`, a width) goes in `boxClassName`. */
export function SearchInput({
  label,
  placeholder = label,
  onChange: oc,
  ...props
}: SearchInputProps) {
  const onChange: InputProps["onChange"] = React.useCallback(
    (e) => oc(e.target.value),
    [oc],
  );

  return (
    <Input
      icon={icon}
      aria-label={label}
      placeholder={placeholder}
      onChange={onChange}
      {...props}
    />
  );
}
