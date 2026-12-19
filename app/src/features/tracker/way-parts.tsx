import type { Gate } from "@/bindings";
import { GoalPart } from "@/features/tracker/goal-part";
import { useItems } from "@/stores/items";

/** Props for {@link WayParts}. */
interface WayPartsProps {
  gate: Gate;
  way: number;
}

/** One way's parts, side by side, each with its mark. Subscribes to how
 * many. */
export function WayParts({ gate, way }: WayPartsProps) {
  const parts = useItems(
    (s) => s.goals[gate]?.progress.ways[way]?.parts.length ?? 0,
  );

  return (
    <ul className="flex flex-wrap gap-x-3 gap-y-0.5">
      {Array.from({ length: parts }, (_, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: a way keeps its parts, so the place is the part.
        <GoalPart key={i} gate={gate} part={i} way={way} />
      ))}
    </ul>
  );
}
