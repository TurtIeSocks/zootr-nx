import { useEffect } from "react";
import type { Cell, SlotRow, Stat } from "@/bindings";
import { BasicDialog, CancelFooter } from "@/components/dialogs";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ItemIcon, Tile } from "@/features/tracker";
import { errorParts } from "@/lib/api";
import { ago, count } from "@/lib/format";
import { pickSlot, usePendingCount } from "@/lib/save/tabs";
import { cn } from "@/lib/utils";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

/** A stone or medallion's side in pixels, about a line of text tall. */
const GEM = 22;

/** Props for {@link SlotList}. */
interface SlotListProps {
  /** Each slot holding a save, newest first. */
  rows: SlotRow[];
}

/** The slots, one row each with what's in it. Picking another with edits
 * pending asks first. */
export function SlotList({ rows }: SlotListProps) {
  const pending = usePendingCount();

  // The question goes with the list.
  useEffect(
    () => () => {
      useShell.setPath("pages.save.asking", undefined);
      useShell.setPath("pages.save.open", undefined);
    },
    [],
  );

  if (rows.length === 0) {
    return (
      <p className="text-ink-muted text-xs">No saves in the save folder yet</p>
    );
  }

  const pick = (row: SlotRow) => {
    const slot = useUi.getState().save.slot;
    if (row.slot === slot || pending === 0)
      return pickSlot(row.slot, row.stamp);
    useShell.setPath("pages.save.asking", { to: row, from: slot, n: pending });
    useShell.setPath("pages.save.open", true);
  };
  const continues = rows.find((r) => r.continues);

  return (
    <>
      <div role="radiogroup" aria-label="Slot" className="flex flex-col gap-1">
        {rows.map((row) => (
          <SlotButton key={row.slot} row={row} onPick={() => pick(row)} />
        ))}
      </div>
      {continues && <ContinueNote slot={continues.slot} />}
      <DiscardDialog />
    </>
  );
}

/** Asks before a switch drops the pending changes. Subscribes to whether it
 * shows and to how many changes it drops. What was asked outlives the
 * dialog's closing, so it reads the same while it fades out. */
function DiscardDialog() {
  const open = useShell((s) => s.pages?.save?.open ?? false);
  const n = useShell((s) => s.pages?.save?.asking?.n ?? 0);

  return (
    <BasicDialog
      open={open}
      onClose={() => useShell.setPath("pages.save.open", false)}
      title={`Discard ${count(n, "change")}?`}
      description={<DiscardWhy />}
    >
      <CancelFooter cancel="Keep Editing">
        <Button
          onClick={() => {
            const asking = useShell.getState().pages?.save?.asking;
            if (asking) pickSlot(asking.to.slot, asking.to.stamp);
            useShell.setPath("pages.save.open", false);
          }}
        >
          Discard and Switch
        </Button>
      </CancelFooter>
    </BasicDialog>
  );
}

/** Says which slots the switch is between. Subscribes to them. */
function DiscardWhy() {
  const from = useShell((s) => s.pages?.save?.asking?.from);
  const to = useShell((s) => s.pages?.save?.asking?.to.slot);

  return (
    <>
      They're for slot {from}. Switching to slot {to} drops them.
    </>
  );
}

/** Says which slot Continue loads, while another's picked. It subscribes to
 * the slot picked. */
function ContinueNote({ slot: continues }: { slot: number }) {
  const slot = useUi((s) => s.save.slot);

  if (slot === null || continues === slot) return null;

  return (
    <p className="text-ink-muted text-xs">
      Continue loads slot {continues}, the one written last.
    </p>
  );
}

/** Props for {@link SlotButton}. */
interface SlotButtonProps {
  row: SlotRow;
  onPick: () => void;
}

/** One slot: when it was written and a short summary of the save. It
 * subscribes to whether it's the slot picked. */
function SlotButton({ row, onPick }: SlotButtonProps) {
  const picked = useUi((s) => s.save.slot === row.slot);

  const { said, details } = errorParts(row.error ?? "");
  const words = <span className="text-danger-ink">{said}</span>;

  return (
    // biome-ignore lint/a11y/useSemanticElements: a row of facts, not a bare radio
    <button
      type="button"
      role="radio"
      aria-checked={picked}
      onClick={onPick}
      className={cn(
        "flex items-center gap-4 rounded-md px-3 py-2 text-left text-[13px] transition-colors duration-(--duration-fast)",
        picked
          ? "bg-primary-soft text-primary-ink"
          : "text-ink hover:bg-surface-sunken",
      )}
    >
      <span className="w-14 font-semibold">Slot {row.slot}</span>
      <span className="w-16 text-ink-muted">{ago(row.stamp)}</span>
      {row.error ? (
        details ? (
          <Tip tip={details}>{words}</Tip>
        ) : (
          words
        )
      ) : (
        <span className="flex flex-1 gap-4">
          {row.child !== null && <span>{row.child ? "Child" : "Adult"}</span>}
          <Gems cells={row.stones} />
          <Gems cells={row.medallions} />
          {row.stats.map((stat) => (
            <StatIcon key={stat.label} stat={stat} />
          ))}
        </span>
      )}
      {row.continues && <Badge variant="info">Continue</Badge>}
    </button>
  );
}

/** A number beside its icon, both greyed at none. */
function StatIcon({ stat }: { stat: Stat }) {
  return (
    <Tip tip={stat.label}>
      <span
        className={cn(
          "flex items-center gap-1 tabular-nums",
          stat.value === 0 && "opacity-28 grayscale",
        )}
      >
        <span
          className="flex items-center justify-center"
          style={{ width: GEM, height: GEM }}
        >
          <ItemIcon icon={stat.icon} glyph={stat.glyph} ink="text-ink" />
        </span>
        {(stat.value / stat.per).toLocaleString()}
        <span className="sr-only"> {stat.label}</span>
      </span>
    </Tip>
  );
}

/** A row of stones or medallions, the missing ones greyed. */
function Gems({ cells }: { cells: Cell[] }) {
  return (
    <span className="flex items-center">
      {cells.map((cell) => (
        <Tile key={cell.label} cell={cell} size={GEM} ink="text-ink" />
      ))}
    </span>
  );
}
