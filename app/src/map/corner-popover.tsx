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
  /** The button's name and tooltip. */
  label: string;
  /** Beside the title, as the settings' help. */
  aside?: ReactNode;
  title: string;
  children: ReactNode;
}

/** An icon button over the map's corner that opens a panel beside it,
 * under `title`. */
export function CornerPopover({
  Icon,
  label,
  aside,
  title,
  children,
}: CornerPopoverProps) {
  return (
    <Popover>
      <Tooltip>
        <TooltipTrigger asChild>
          <PopoverTrigger asChild>
            <Button
              size="icon-sm"
              variant="secondary"
              className="shadow-md"
              aria-label={label}
            >
              <Icon />
            </Button>
          </PopoverTrigger>
        </TooltipTrigger>
        <TooltipContent side="left">{label}</TooltipContent>
      </Tooltip>
      <PopoverContent
        side="left"
        align="start"
        className="flex w-80 flex-col gap-3"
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
