import type { Gate } from "@/bindings";
import { WayParts } from "@/features/tracker/way-parts";
import { useItems } from "@/stores/items";

/** Props for {@link GoalWay}. */
interface GoalWayProps {
  gate: Gate;
  /** The way's place in the gate's line, closest first. */
  way: number;
}

/** One way to meet an `or` goal, on one line: ✓ or ○, then each of its
 * parts with its own mark. */
export function GoalWay({ gate, way }: GoalWayProps) {
  const met = useItems((s) => s.goals[gate]?.progress.ways[way]?.met);

  return (
    <li
      className="flex items-start gap-1"
      aria-label={`Way ${way + 1}: ${met ? "done" : "not yet"}`}
    >
      <span aria-hidden className="w-3 text-center">
        {met ? "✓" : "○"}
      </span>
      <WayParts gate={gate} way={way} />
    </li>
  );
}
