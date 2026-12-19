import type { Gate } from "@/bindings";
import { GoalPart } from "@/features/tracker/goal-part";
import { GoalWay } from "@/features/tracker/goal-way";
import { useItems } from "@/stores/items";

/** Props for {@link GoalList}. */
interface GoalListProps {
  gate: Gate;
}

/** A gate's parts, one a line, or its ways when the goal is an `or`.
 * Subscribes to how many of each. */
export function GoalList({ gate }: GoalListProps) {
  const parts = useItems((s) => s.goals[gate]?.progress.parts.length ?? 0);
  const ways = useItems((s) => s.goals[gate]?.progress.ways.length ?? 0);

  return (
    <ul className="mt-1 flex flex-col gap-0.5">
      {ways > 0
        ? Array.from({ length: ways }, (_, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: a way is its place, closest first.
            <GoalWay key={i} gate={gate} way={i} />
          ))
        : Array.from({ length: parts }, (_, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: a seed's goal keeps its parts, so the place is the part.
            <GoalPart key={i} gate={gate} part={i} />
          ))}
    </ul>
  );
}
