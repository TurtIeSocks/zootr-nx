import type { Gate } from "@/bindings";
import { GoalList } from "@/features/tracker/goal-list";
import { useInk } from "@/features/tracker/use-ink";
import { cn } from "@/lib/utils";
import { AWAITS, useItems } from "@/stores/items";

/** Each gate as the strip names it. */
const NAMES: Record<Gate, string> = {
  Bridge: "Rainbow Bridge",
  GanonsBossKey: "Ganon's Boss Key",
  Win: "Triforce Hunt",
};

/** Props for {@link GoalRow}. */
interface GoalRowProps {
  gate: Gate;
}

/** One gate's goal: its name and how many parts it needs, then each part
 * on its own line with its mark. A goal of several ways (an `or`) lists
 * each way on its line instead, closest first. Gold once the goal is met.
 * It takes the grid's width and wraps inside it. */
export function GoalRow({ gate }: GoalRowProps) {
  const parts = useItems((s) => s.goals[gate]?.progress.parts.length);
  const met = useItems((s) => s.goals[gate]?.progress.met);

  const ink = useInk();

  if (parts === undefined) return null;

  return (
    <div
      className={cn(
        "w-0 min-w-full rounded-md border px-2.5 py-1.5 text-xs",
        met
          ? "border-gold bg-gold-soft text-gold-ink"
          : ["border-current/20", ink],
      )}
    >
      <p className="flex flex-wrap items-baseline gap-x-2">
        <span className="font-semibold">{NAMES[gate]}</span>
        <GoalWords gate={gate} />
      </p>
      <GoalList gate={gate} />
    </div>
  );
}

/** That every part below is needed, or any one way, or once met, that
 * the gate awaits. A goal of one part needs no word on it. */
function GoalWords({ gate }: GoalRowProps) {
  const met = useItems((s) => s.goals[gate]?.progress.met);
  const parts = useItems((s) => s.goals[gate]?.progress.parts.length ?? 0);
  const ways = useItems((s) => s.goals[gate]?.progress.ways.length ?? 0);

  if (met) return <span>{AWAITS[gate]}</span>;

  if (ways > 0) return <span className="opacity-75">needs one of</span>;

  if (parts < 2) return null;

  return (
    <span className="opacity-75">
      {parts === 2 ? "needs both" : `needs all ${parts}`}
    </span>
  );
}
