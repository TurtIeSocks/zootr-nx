import { Pause, Play } from "lucide-react";
import { useEffect, useState } from "react";
import { TipButton } from "@/components/tip-button";
import { useLastStep } from "@/routes/dev-map/use-last-step";
import { setStep, useBench } from "@/stores/bench";

/** How long play waits on each sphere, in ms. */
const BEAT_MS = 700;

/** Plays the slider on a sphere at a time, from the start if it's at the
 * end, until it reaches the last. It subscribes to the last. */
export function PlayButton() {
  const last = useLastStep();

  const [playing, setPlaying] = useState(false);

  useEffect(() => {
    if (!playing) return;
    const id = setInterval(() => {
      const { step } = useBench.getState();
      if (step >= last) setPlaying(false);
      else setStep(step + 1);
    }, BEAT_MS);
    return () => clearInterval(id);
  }, [playing, last]);

  return (
    <TipButton
      label={playing ? "Pause" : "Play"}
      tip={playing ? "Stop on this sphere" : "Walk the spheres on"}
      variant="ghost"
      disabled={last === 0}
      onClick={() => {
        if (!playing && useBench.getState().step >= last) setStep(0);
        setPlaying(!playing);
      }}
    >
      {playing ? <Pause /> : <Play />}
    </TipButton>
  );
}
