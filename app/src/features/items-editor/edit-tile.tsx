import React from "react";
import type { Cell, Intent } from "@/bindings";
import { Tip } from "@/components/tip";
import { ChangedDot } from "@/components/ui/badge";
import { Tile } from "@/features/tracker";
import { CountButton } from "./count-button";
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

const MEMO_KEYS: (keyof Cell)[] = ["tier", "count", "hidden", "label", "icon"];

export const EditTile = React.memo(
  EditTileBase,
  (prev, next) =>
    prev.staged === next.staged &&
    prev.cap === next.cap &&
    MEMO_KEYS.every((k) => prev.cell[k] === next.cell[k]),
);

/** A tile as a button, with its count as a button of its own. */
function EditTileBase({ cell, cap, staged, onClick }: EditTileProps) {
  const absent = cell.tiers === 0;

  return (
    <div className="relative">
      <Tip
        tip={
          (cell.tiers || 0) > 1
            ? `${cell.label}: click for the next, right click or Backspace for the one before`
            : cell.label
        }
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
