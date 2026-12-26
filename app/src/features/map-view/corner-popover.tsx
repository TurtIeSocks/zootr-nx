import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";

/** Props for {@link CornerPopover}. */
interface CornerPopoverProps {
  Icon: LucideIcon;
  /** The button's name, and its tooltip where `tip` isn't given. */
  label: string;
  tip?: string;
  /** Lights the button, as a toggle's that's on. */
  lit?: boolean;
  /** Beside the title, as the settings' help. */
  aside?: ReactNode;
  title: string;
  /** What's off inside, ridden on the button so a changed panel doesn't
   * look untouched. */
  badge?: number;
  children: ReactNode;
}

/** An icon button over the map's corner that opens a panel beside it,
 * under `title`. */
export function CornerPopover({
  Icon,
  label,
  tip = label,
  lit = false,
  aside,
  title,
  badge,
  children,
}: CornerPopoverProps) {
  return (
    <Popover>
      <Tooltip>
        <TooltipTrigger asChild>
          <PopoverTrigger asChild>
            <Button
              size="icon-sm"
              variant={lit ? "selected" : "secondary"}
              className="relative shadow-md"
              aria-label={label}
            >
              <Icon />
              {!!badge && (
                <span
                  data-count
                  className="absolute -top-1 -right-1 flex h-4 min-w-4 items-center justify-center rounded-full bg-surface-sunken px-1 text-[10px] tabular-nums text-ink-muted"
                >
                  {badge}
                </span>
              )}
            </Button>
          </PopoverTrigger>
        </TooltipTrigger>
        <TooltipContent side="left">{tip}</TooltipContent>
      </Tooltip>
      <PopoverContent
        side="left"
        align="start"
        className="flex w-84 flex-col gap-3"
      >
        <div className="flex items-center justify-between">
          <h2 className="font-medium text-sm">{title}</h2>
          {aside}
        </div>
        {children}
      </PopoverContent>
    </Popover>
  );
}
