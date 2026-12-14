import type { Cell, Intent } from "@/bindings";
import { Input } from "@/components/ui/input";

/** Props for {@link CountForm}. */
interface CountFormProps {
  cell: Cell;
  cap: number | null;
  onCount: (intent: Intent) => void;
}

/** The field for how many, which starts from the count the cell holds. */
export function CountForm({ cell, cap, onCount }: CountFormProps) {
  return (
    <form
      className="flex flex-col gap-1.5"
      onSubmit={(e) => {
        e.preventDefault();
        const count = new FormData(e.currentTarget).get("count");
        onCount({ count: Number(count) || 0 });
      }}
    >
      <Input
        aria-label={`How many ${cell.label}`}
        type="number"
        min={0}
        max={cap ?? undefined}
        autoFocus
        name="count"
        defaultValue={cell.count ?? 0}
      />
      {cap !== null && <p className="text-ink-muted text-xs">Up to {cap}</p>}
    </form>
  );
}
