import { Pause, Play } from "lucide-react";
import { type RefObject, useEffect, useState } from "react";
import { TipButton } from "@/components/tip-button";
import type { Model } from "./model-mesh";
import { type Stage, stage } from "./model-stage";

/** Props for {@link Turntable}. */
interface TurntableProps {
  /** What the stage is built into. */
  box: RefObject<HTMLDivElement | null>;
  /** Where the stage is kept, for as long as it's open. */
  at: RefObject<Stage | null>;
  /** Clears the model drawn, when the stage is taken down. */
  setModel: (model: Model | null) => void;
}

/** Builds the stage in `box`, and is the button that stops or restarts
 * its turning. A drag stops the turning too. */
export function Turntable({ box, at, setModel }: TurntableProps) {
  const [turning, setTurning] = useState(true);

  const toggleTurning = () => {
    const controls = at.current?.controls;
    if (!controls) return;
    controls.autoRotate = !turning;
    setTurning(!turning);
  };

  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const [s, close] = stage(el, () => setTurning(false));
    at.current = s;
    return () => {
      at.current = null;
      setModel(null);
      close();
    };
  }, [box, at, setModel]);

  return (
    <TipButton
      label={turning ? "Stop turning" : "Turn on its own"}
      tip={turning ? "Stop turning" : "Turn on its own"}
      pressed={turning}
      onClick={toggleTurning}
      className="absolute right-2 bottom-2"
    >
      {turning ? <Pause /> : <Play />}
    </TipButton>
  );
}
