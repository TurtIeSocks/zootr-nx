import { CheckboxField } from "@/components/toggle-field";
import { PlayButton } from "@/routes/dev-map/play-button";
import { SphereSlider } from "@/routes/dev-map/sphere-slider";
import { StepButton } from "@/routes/dev-map/step-button";
import { useLastStep } from "@/routes/dev-map/use-last-step";
import { setEverything, setHero, useBench } from "@/stores/bench";

/** The slider under the map, with its step and play buttons, and the switch
 * to walk the hero's checks alone. */
export function SphereBar() {
  return (
    <div className="flex items-center gap-2 border-line border-t px-3 py-2">
      <StepButton by={-1} />
      <PlayButton />
      <StepButton by={1} />
      <SphereSlider />
      <StepLabel />
      <HeroOnly />
      <Everything />
    </div>
  );
}

/** Which step the slider is at. It subscribes to the step and the last. */
function StepLabel() {
  const step = useBench((s) => s.step);
  const hero = useBench((s) => s.hero);

  const last = useLastStep();

  return (
    <span className="w-28 shrink-0 text-ink-muted text-xs tabular-nums">
      {hero ? "Hero item" : "Round"} {Math.min(step, last)} of {last}
    </span>
  );
}

/** Steps through the hero's checks alone. It subscribes to the switch. */
function HeroOnly() {
  const hero = useBench((s) => s.hero);

  return <CheckboxField label="Hero only" checked={hero} onChange={setHero} />;
}

/** Draws every arrow of the round the slider lights next, not the picked
 * check's chain. It subscribes to the switch. */
function Everything() {
  const everything = useBench((s) => s.everything);

  return (
    <CheckboxField
      label="Everything"
      checked={everything}
      onChange={setEverything}
    />
  );
}
