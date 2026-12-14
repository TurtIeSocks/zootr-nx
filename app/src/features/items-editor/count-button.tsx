import { useState } from "react";
import type { Cell, Intent } from "@/bindings";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { BADGE } from "@/lib/items/layout";
import { cn } from "@/lib/utils";
import { CountForm } from "./count-form";

/** Props for {@link CountButton}. */
interface CountButtonProps {
  cell: Cell;
  cap: number | null;
  onCount: (intent: Intent) => void;
}

/** The count on a tile, which opens a field for how many. */
export function CountButton({ cell, cap, onCount }: CountButtonProps) {
  const [open, setOpen] = useState(false);

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <button
          type="button"
          aria-label={`${cell.label}: ${cell.count}`}
          className={cn(BADGE, "cursor-pointer hover:bg-primary")}
        >
          {cell.count}
        </button>
      </PopoverTrigger>
      <PopoverContent className="w-44 p-3">
        <CountForm
          cell={cell}
          cap={cap}
          onCount={(intent) => {
            onCount(intent);
            setOpen(false);
          }}
        />
      </PopoverContent>
    </Popover>
  );
}
