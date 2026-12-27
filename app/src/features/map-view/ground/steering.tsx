import {
  useEffect,
  useEffectEvent,
  useImperativeHandle,
  useState,
} from "react";
import { useBoxPick } from "@/features/map-view/box-select";
import { deselect } from "@/features/map-view/dev-picks";
import type { MapSvgProps } from "@/features/map-view/map-svg";
import { Marquee } from "@/features/map-view/marquee";
import { useTurns } from "@/features/map-view/use-turns";
import { type Box, inside, xyz } from "@/lib/map/levels";
import { zoomed } from "./sight";
import type { Stage } from "./stage";
import { steer } from "./steer";

/** Props for {@link Steering}. */
interface SteeringProps
  extends Pick<MapSvgProps, "state" | "rows" | "level" | "onMove" | "zoomBy"> {
  stage: Stage;
}

/** Moves the 3D map by its pointer, its wheel and the zoom buttons. A click
 * on nothing closes dev mode's card, and a shift drag draws a box, which
 * takes the checks in plain view. */
export function Steering({ stage, onMove, zoomBy, ...shown }: SteeringProps) {
  const turns = useTurns() !== "off";
  // About the middle, so it doesn't stop Follow as the wheel does.
  useImperativeHandle(
    zoomBy,
    () => (k) => {
      const middle = turns ? stage.sight().at : stage.center();
      stage.turn(zoomed(stage.sight(), middle, k, stage.home()));
    },
    [stage, turns],
  );
  const pick = useBoxPick(shown, (box, pins) => {
    const boxed = pins.filter((p) => {
      const at = stage.project(xyz(p));
      return at && inside(box, ...at);
    });
    const hidden = stage.hidden(boxed.map(xyz));
    return boxed.filter((_, i) => !hidden[i]);
  });
  // The drag asks as it starts: a new draw doesn't stop one.
  const asked = useEffectEvent(pick);
  const fixed = useEffectEvent(() => turns);

  const [box, setBox] = useState<Box | null>(null);

  useEffect(
    () =>
      steer(stage, () => onMove?.(), deselect, {
        pick: () => asked(),
        show: setBox,
        pinned: () => fixed(),
      }),
    [stage, onMove],
  );

  if (!box) return null;

  return (
    <svg
      role="presentation"
      className="pointer-events-none absolute inset-0 size-full"
    >
      <Marquee box={box} r={MARQUEE} />
    </svg>
  );
}

/** The box's line, as a pin's radius in pixels. */
const MARQUEE = 10;
