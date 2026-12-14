import type { ComponentProps } from "react";
import { cn } from "@/lib/utils";
import { Button } from "./button";
import { ButtonGroup } from "./button-group";

export interface BaseOption {
  id: unknown;
  label: string;
  /** This one option can't be picked. */
  disabled?: boolean;
}

interface Props<T extends BaseOption>
  extends Omit<ComponentProps<"div">, "onChange"> {
  options: readonly T[];
  value: T["id"] | undefined;
  onValueChange: (id: T["id"]) => void;
  /** Stretch to the container with equal segments. */
  full?: boolean;
  /** Every option can't be picked. */
  disabled?: boolean;
  /** Stacked top to bottom, as over a map's corner. */
  vertical?: boolean;
}

/** Two to four short options, the picked one riding a sliding indicator.
 * Each option is a pressed or unpressed button. */
export function Segmented<T extends BaseOption>({
  options,
  value,
  onValueChange,
  full,
  disabled,
  vertical,
  className,
  ...props
}: Props<T>) {
  return (
    <ButtonGroup
      {...props}
      orientation={vertical ? "vertical" : "horizontal"}
      className={cn(full && "w-full", className)}
    >
      {options.map((o) => (
        <Button
          key={`${o.id}`}
          type="button"
          size="sm"
          variant={o.id === value ? "selected" : "secondary"}
          aria-pressed={o.id === value}
          disabled={disabled || o.disabled}
          onClick={() => onValueChange(o.id)}
          className={cn(full && "flex-1")}
        >
          {o.label}
        </Button>
      ))}
    </ButtonGroup>
  );
}
