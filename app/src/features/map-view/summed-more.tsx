import type { DevSets } from "@/bindings";
import { SummedCapped } from "@/features/map-view/summed-capped";
import { SummedToggle } from "@/features/map-view/summed-toggle";

/** Show all, or fewer, and the note that the search kept only so many. */
export function SummedMore({ sets }: { sets: DevSets }) {
  return (
    <>
      <SummedToggle count={sets.sets.length} />
      {sets.capped && <SummedCapped count={sets.sets.length} />}
    </>
  );
}
