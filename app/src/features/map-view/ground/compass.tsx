import { useEffect, useRef } from "react";
import { TipButton } from "@/components/tip-button";
import { useTurns } from "@/features/map-view/use-turns";
import { northUp } from "./sight";
import type { Stage } from "./stage";

/** Props for {@link Compass}. */
interface CompassProps {
  stage: Stage;
  /** The map moved by hand. */
  onMove?: () => void;
}

/** Points north. A click looks straight down, north up. */
export function Compass({ stage, onMove }: CompassProps) {
  const turns = useTurns() !== "off";

  const needle = useRef<SVGSVGElement>(null);

  // Set straight on it: a drag turns it every frame, too often to render.
  useEffect(() => {
    const point = () => {
      if (needle.current)
        needle.current.style.transform = `rotate(${stage.sight().yaw}rad)`;
    };
    point();
    return stage.watch(point);
  }, [stage]);

  return (
    <TipButton
      label="Look straight down"
      tip="Look straight down, north up"
      className="absolute right-14 bottom-3 z-10 rounded-full shadow-md"
      onClick={() => {
        // The game would turn it straight back.
        if (turns) onMove?.();
        stage.center();
        stage.turn(northUp(stage.sight()));
      }}
    >
      <svg ref={needle} viewBox="-12 -12 24 24" aria-hidden>
        <path d="M0 -10 L4 0 L-4 0 Z" className="fill-red-500" />
        <path d="M0 10 L4 0 L-4 0 Z" className="fill-current opacity-50" />
      </svg>
    </TipButton>
  );
}
