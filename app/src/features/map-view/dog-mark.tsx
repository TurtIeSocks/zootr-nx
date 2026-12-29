import type { HintPin } from "@/bindings";
import { DogDisc } from "@/features/map-view/dog-disc";
import { Placed } from "@/features/map-view/placed";
import { xyz } from "@/lib/map/levels";
import { useItems } from "@/stores/items";

/** Props for {@link DogMark}. */
interface DogMarkProps {
  pin: HintPin;
  r: number;
}

/** A dog where Link found it. One he hasn't found draws nothing, so the map
 * never tells where it is. */
export function DogMark({ pin, r }: DogMarkProps) {
  const found = useItems((s) => s.dogs[pin.name]?.found);

  if (!found) return null;

  return (
    <Placed at={xyz(pin)}>
      <title>{`${pin.name}, found in ${found}`}</title>
      <DogDisc name={pin.name} r={r} />
    </Placed>
  );
}
