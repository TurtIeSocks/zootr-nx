import { useState } from "react";
import type { Cell, Intent } from "@/bindings";
import { Tip } from "@/components/tip";
import { ChangedDot } from "@/components/ui/badge";
import { Input } from "@/components/ui/input";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { Tile } from "@/features/tracker";
import { BADGE } from "@/lib/items/layout";
import { cn } from "@/lib/utils";
import { INK, SIZE } from "./layout";

/** Props for {@link EditTile}. */
interface EditTileProps {
  cell: Cell;
  /** The most a counted cell holds. */
  cap: number | null;
  /** A pending edit changes it. */
  staged: boolean;
  onClick: (intent: Intent) => void;
}

/** A tile as a button, with its count as a button of its own. */
export function EditTile({ cell, cap, staged, onClick }: EditTileProps) {
  const absent = cell.tiers === 0;

  return (
    <div className="relative">
      <Tip
        tip={`${cell.label}: click for the next, right click or Backspace for the one before`}
      >
        <button
          type="button"
          disabled={absent}
          className="rounded-sm transition-colors duration-(--duration-fast) hover:bg-surface-sunken disabled:pointer-events-none"
          onClick={() => onClick("up")}
          onContextMenu={(e) => {
            e.preventDefault();
            onClick("down");
          }}
          // The menu key and Shift+F10 only raise a context menu on some
          // platforms (a Mac has neither), so a key of our own goes down.
          onKeyDown={(e) => {
            if (e.key !== "Backspace") return;
            e.preventDefault();
            onClick("down");
          }}
        >
          <Tile cell={cell} size={SIZE} ink={INK} noCount />
          {staged && <span className="sr-only"> (changed)</span>}
        </button>
      </Tip>
      {cell.count !== null && cell.tier > 0 && (
        <CountButton cell={cell} cap={cap} onCount={onClick} />
      )}
      {staged && <ChangedDot className="absolute top-0.5 right-0.5 size-2" />}
    </div>
  );
}

/** Props for {@link CountButton}. */
interface CountButtonProps {
  cell: Cell;
  cap: number | null;
  onCount: (intent: Intent) => void;
}

/** The count on a tile, which opens a field for how many. */
function CountButton({ cell, cap, onCount }: CountButtonProps) {
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState("");

  return (
    <Popover
      open={open}
      onOpenChange={(o) => {
        setOpen(o);
        if (o) setDraft(String(cell.count ?? 0));
      }}
    >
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
        <form
          className="flex flex-col gap-1.5"
          onSubmit={(e) => {
            e.preventDefault();
            onCount({ count: Number(draft) || 0 });
            setOpen(false);
          }}
        >
          <Input
            aria-label={`How many ${cell.label}`}
            type="number"
            min={0}
            max={cap ?? undefined}
            autoFocus
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
          />
          {cap !== null && (
            <p className="text-ink-muted text-xs">Up to {cap}</p>
          )}
        </form>
      </PopoverContent>
    </Popover>
  );
}
