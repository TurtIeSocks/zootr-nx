import type { MapState } from "@/bindings";
import { DogMark } from "@/features/map-view/dog-mark";
import { HINT_R } from "@/features/map-view/pin-size";
import { dogsOn, type Level } from "@/lib/map/levels";

/** Props for {@link DogMarks}. */
interface DogMarksProps {
  state: MapState;
  level: Level;
  /** A pin's radius at the size setting's 1. */
  r: number;
}

/** A mark for each dog on this level that Link has found. */
export function DogMarks({ state, level, r }: DogMarksProps) {
  return dogsOn(state, level).map((pin) => (
    <DogMark key={`${pin.map}-${pin.name}`} pin={pin} r={r * HINT_R} />
  ));
}
