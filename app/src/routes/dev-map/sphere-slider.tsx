import { Slider } from "@/components/ui/slider";
import { useLastStep } from "@/routes/dev-map/use-last-step";
import { setStep, useBench } from "@/stores/bench";

/** The sphere slider, from 0 (the start) to the last round. It subscribes
 * to the step and the last. */
export function SphereSlider() {
  const step = useBench((s) => s.step);

  const last = useLastStep();

  return (
    <Slider
      aria-label="Sphere"
      min={0}
      max={last}
      step={1}
      disabled={last === 0}
      value={[Math.min(step, last)]}
      onValueChange={([to]) => setStep(to ?? 0)}
      className="min-w-24 flex-1"
    />
  );
}
