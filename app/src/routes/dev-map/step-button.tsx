import { ChevronLeft, ChevronRight } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { useLastStep } from "@/routes/dev-map/use-last-step";
import { setStep, useBench } from "@/stores/bench";

/** Props for {@link StepButton}. */
interface StepButtonProps {
  /** Which way it steps: back one round, or on. */
  by: -1 | 1;
}

/** One step back or on. It subscribes to the step and the last, to stop at
 * the ends. */
export function StepButton({ by }: StepButtonProps) {
  const step = useBench((s) => s.step);

  const last = useLastStep();

  const to = Math.min(step, last) + by;
  const back = by < 0;

  return (
    <TipButton
      label={back ? "Previous sphere" : "Next sphere"}
      tip={back ? "Back one sphere" : "On one sphere"}
      variant="ghost"
      disabled={to < 0 || to > last}
      onClick={() => setStep(to)}
    >
      {back ? <ChevronLeft /> : <ChevronRight />}
    </TipButton>
  );
}
