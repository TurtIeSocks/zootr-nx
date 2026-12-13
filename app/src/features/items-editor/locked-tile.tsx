import { Lock } from "lucide-react";
import type { Cell } from "@/bindings";
import { Tip } from "@/components/tip";
import { Tile } from "@/features/tracker";
import { INK, SIZE } from "./layout";

/** Props for {@link LockedTile}. */
interface LockedTileProps {
  cell: Cell;
  /** Why it's locked: the setting that gives it, or the one it needs. */
  why: string;
}

/** A tile a setting gives or keeps out: held or not, with a lock, and a
 * click does nothing. The tooltip names the setting to change. */
export function LockedTile({ cell, why }: LockedTileProps) {
  return (
    <div className="relative">
      <Tip tip={why}>
        <button
          type="button"
          aria-disabled
          aria-label={`${cell.label}, ${why.charAt(0).toLowerCase()}${why.slice(1)}`}
          className="cursor-default rounded-sm"
        >
          <Tile cell={cell} size={SIZE} ink={INK} noCount />
        </button>
      </Tip>
      <Lock
        aria-hidden
        className="absolute right-0 bottom-0 size-3 rounded-sm bg-surface p-px text-ink-muted"
      />
    </div>
  );
}
