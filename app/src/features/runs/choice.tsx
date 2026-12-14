import type { LucideIcon } from "lucide-react";
import { RadioGroup } from "radix-ui";
import { type ReactNode, useId } from "react";
import type { StartKind } from "@/features/runs/start";
import { cn } from "@/lib/utils";

/** Props for {@link Choice}. */
interface ChoiceProps {
  kind: StartKind;
  picked: StartKind;
  icon: LucideIcon;
  label: string;
  line: ReactNode;
  disabled?: boolean;
  /** The picker, shown while the row is picked. */
  children?: ReactNode;
}

/** One radio row, opening to its picker while it is the one picked. */
export function Choice({
  kind,
  picked,
  icon: Icon,
  label,
  line,
  disabled,
  children,
}: ChoiceProps) {
  const id = useId();

  const open = kind === picked;

  return (
    <div
      data-open={open}
      className={cn(
        "transition-colors duration-(--duration-fast)",
        open && "bg-primary-soft",
      )}
    >
      <label
        htmlFor={id}
        className={cn(
          "flex cursor-pointer items-center gap-3 px-3 py-2.5",
          disabled && "cursor-not-allowed opacity-60",
        )}
      >
        <RadioGroup.Item
          id={id}
          value={kind}
          disabled={disabled}
          className="grid size-4.5 shrink-0 place-items-center rounded-full border-[1.5px] border-control-border bg-surface outline-none focus-visible:shadow-[0_0_0_1px_var(--focus)] data-[state=checked]:border-primary data-[state=checked]:bg-primary"
        >
          <RadioGroup.Indicator className="size-1.5 rounded-full bg-on-primary" />
        </RadioGroup.Item>
        <Icon
          aria-hidden
          className={cn(
            "size-4 shrink-0 text-ink-muted",
            open && (kind === "slot" ? "text-ap-ink" : "text-primary-ink"),
          )}
        />
        <span className="min-w-0 text-[13px]">
          <span className="font-semibold text-sm">{label}</span>{" "}
          <span className="text-ink-muted">{line}</span>
        </span>
      </label>
      {open && children && (
        <div className="flex flex-col gap-2 pr-3 pb-3 pl-[46px]">
          {children}
        </div>
      )}
    </div>
  );
}
