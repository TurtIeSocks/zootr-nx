import type { Gate } from "@/bindings";
import { GoalPart } from "@/features/tracker/goal-part";
import { useInk } from "@/features/tracker/use-ink";
import { cn } from "@/lib/utils";
import { AWAITS, useItems } from "@/stores/items";

/** Each gate as the strip names it. */
const NAMES: Record<Gate, string> = {
  Bridge: "Rainbow Bridge",
  GanonsBossKey: "Ganon's Boss Key",
};

/** Props for {@link GoalRow}. */
interface GoalRowProps {
  gate: Gate;
}

/** One gate's goal: what it asks, then each part with its mark. Gold once
 * the goal is met. It takes the grid's width and wraps inside it. */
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
      <ul className="mt-1 flex flex-wrap gap-x-3 gap-y-1">
        {Array.from({ length: parts }, (_, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: a seed's goal keeps its parts, so the place is the part.
          <GoalPart key={i} gate={gate} part={i} />
        ))}
      </ul>
    </div>
  );
}

/** The goal in words, or once met, that the gate awaits. */
function GoalWords({ gate }: GoalRowProps) {
  const met = useItems((s) => s.goals[gate]?.progress.met);
  const reads = useItems((s) => s.goals[gate]?.reads);

  return (
    <span className={cn(!met && "opacity-75")}>
      {met ? AWAITS[gate] : reads}
    </span>
  );
}
