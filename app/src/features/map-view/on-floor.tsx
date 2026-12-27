import type { ReactNode } from "react";
import type { MapLevel } from "@/bindings";
import { Placed } from "@/features/map-view/placed";
import { useStood } from "@/features/map-view/view-3d";

/** Props for {@link OnFloor}. */
interface OnFloorProps {
  /** Its x and z, in m. */
  at: readonly [x: number, z: number, y?: number];
  /** Which floor it stands on. */
  on: MapLevel;
  /** Drawn round 0,0. */
  children: ReactNode;
}

/** A mark {@link Placed} on the floor at a spot known only from above. */
export function OnFloor({ at, on, children }: OnFloorProps) {
  const y = useStood(at, on);

  return <Placed at={[at[0], y, at[1]]}>{children}</Placed>;
}
