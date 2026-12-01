import type { ReactNode } from "react";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { cn } from "@/lib/utils";

/** Props for {@link SwitchField} and {@link CheckboxField}. */
interface ToggleFieldProps {
  label: ReactNode;
  checked: boolean;
  onChange: (on: boolean) => void;
  /** Classes for the row: its place in the bar, a tighter gap. */
  className?: string;
}

/** Props for {@link SwitchField}. */
interface SwitchFieldProps extends ToggleFieldProps {
  /** The switch's id, which its label points at. */
  id: string;
  /** Classes for the label. */
  labelClassName?: string;
}

/** A switch with its label after it. */
export function SwitchField({
  id,
  label,
  checked,
  onChange,
  className,
  labelClassName,
}: SwitchFieldProps) {
  return (
    <div className={cn("flex items-center gap-2", className)}>
      <Switch id={id} checked={checked} onCheckedChange={onChange} />
      <Label htmlFor={id} className={labelClassName}>
        {label}
      </Label>
    </div>
  );
}

/** A checkbox inside its label, the whole label clicking it. */
export function CheckboxField({
  label,
  checked,
  onChange,
  className,
}: ToggleFieldProps) {
  return (
    // biome-ignore lint/a11y/noLabelWithoutControl: the checkbox inside is the control
    <label
      className={cn(
        "flex cursor-pointer items-center gap-2 text-[13px]",
        className,
      )}
    >
      <Checkbox
        checked={checked}
        onCheckedChange={(c) => onChange(c === true)}
      />
      {label}
    </label>
  );
}
