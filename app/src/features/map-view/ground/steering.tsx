import { type RefObject, useEffect, useImperativeHandle } from "react";
import { deselect } from "@/features/map-view/dev-picks";
import { zoomed } from "./sight";
import type { Stage } from "./stage";
import { steer } from "./steer";

/** Props for {@link Steering}. */
interface SteeringProps {
  stage: Stage;
  /** The map dragged, turned or zoomed by hand. */
  onMove?: () => void;
  /** Takes the function that zooms the map by a factor, for its buttons. */
  zoomBy: RefObject<((k: number) => void) | null>;
}

/** Moves the 3D map by its pointer, its wheel and the zoom buttons. A click
 * on nothing closes dev mode's card. It draws nothing. */
export function Steering({ stage, onMove, zoomBy }: SteeringProps) {
  // About the middle, so it doesn't stop Follow as the wheel does.
  useImperativeHandle(
    zoomBy,
    () => (k) => {
      const middle = stage.center();
      stage.turn(zoomed(stage.sight(), middle, k, stage.home()));
    },
    [stage],
  );

  useEffect(() => steer(stage, () => onMove?.(), deselect), [stage, onMove]);

  return null;
}
