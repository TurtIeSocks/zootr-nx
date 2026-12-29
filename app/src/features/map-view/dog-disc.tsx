import { Dog } from "lucide-react";
import { isLight } from "@/lib/colors";
import { useItems } from "@/stores/items";
import { useUi } from "@/stores/ui";

/** Props for {@link DogDisc}. */
interface DogDiscProps {
  /** The dog's name. */
  name: string;
  /** Its radius at the Hints size's 1. */
  r: number;
}

/** A dog in its coat, edged in the color of its face, drawn round 0,0. */
export function DogDisc({ name, r }: DogDiscProps) {
  const coat = useItems((s) => s.dogs[name]?.coat) ?? "";
  const face = useItems((s) => s.dogs[name]?.face);
  const size = useUi((s) => s.mapHintSize);

  return (
    <g
      transform={`scale(${r * size})`}
      fill={coat}
      stroke={face}
      className={isLight(coat) ? "text-neutral-900" : "text-white"}
    >
      <circle r={1.15} fill="var(--color-surface)" stroke="none" />
      <circle r={0.9} strokeWidth={0.2} />
      <Dog aria-hidden x={-0.6} y={-0.6} size={1.2} />
    </g>
  );
}
