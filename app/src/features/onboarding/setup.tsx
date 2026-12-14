import { Check, Loader2 } from "lucide-react";
import { useState } from "react";
import { GhostButton } from "@/components/buttons/ghost";
import { InlineError } from "@/components/callout";
import { Button } from "@/components/ui/button";
import { WhyButton } from "@/components/why-button";
import { FirstRunStep } from "@/features/onboarding/first-run-step";
import { GameStep } from "@/features/onboarding/game-step";
import { START, type Where, whereDone } from "@/features/onboarding/where";
import { WhereStep } from "@/features/onboarding/where-step";
import type { RunDraft } from "@/features/runs";
import { MAC } from "@/lib/platform";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { cn } from "@/lib/utils";
import { saveConfig, useConfig } from "@/stores/config";
import { useNoDump, useSeeds } from "@/stores/seeds";
import { type SetupStep, STEPS, skipSetup, useSetup } from "@/stores/setup";

/** The first launch's stepper: the game dump and icons, where you play, and
 * the first playthrough. Next waits until a step is done, Back keeps what
 * was answered, and Skip leaves for the Playthroughs page. */
export function Setup() {
  // biome-ignore lint/plugin/subscriptionLands: the bar, the steps and both buttons read it and Next and Back write it; no one element owns it.
  const [step, setStep] = useState(() => useSetup.getState().step);
  // With a dump already, the answer is what it was; a new dump defaults to Yes.
  // biome-ignore lint/plugin/subscriptionLands: Skip and Next save it from the stepper, and the game step, which unmounts, shows it.
  const [icons, setIcons] = useState(() => {
    const { game, game_assets } = useConfig.getState().config;
    return game ? game_assets : true;
  });
  // biome-ignore lint/plugin/subscriptionLands: the where step writes it and Next reads it; the step unmounts and keeps its answers here.
  const [where, setWhere] = useState(START);
  // biome-ignore lint/plugin/subscriptionLands: the first-run step unmounts on Back and keeps its answers here.
  const [run, setRun] = useState<RunDraft>({ target: "", name: "", note: "" });
  // biome-ignore lint/plugin/subscriptionLands: read once when the stepper opens; Next remounts as steps change, so it cannot keep it.
  const [hadTargets] = useState(
    () => useConfig.getState().config.targets.length > 0,
  );

  /** Saves the icons answer once there is a dump to read them from. */
  const saveIcons = async () => {
    const { game, game_assets } = useConfig.getState().config;
    const ready = game !== null && useSeeds.getState().status.game;
    if (ready && icons !== game_assets)
      await saveConfig({ game_assets: icons });
  };
  const next = async () => {
    await saveIcons();
    setStep((s) => Math.min(s + 1, 2) as SetupStep);
  };
  const skip = async () => {
    await saveIcons();
    skipSetup();
  };

  return (
    <div className="flex h-full flex-col bg-canvas">
      <RequestProvider inline>
        <div
          data-tauri-drag-region
          className={cn(
            "flex h-(--titlebar) shrink-0 items-center px-4",
            MAC ? "justify-end" : "justify-between",
          )}
        >
          <SkipButton onSkip={skip} />
        </div>
        <main className="min-h-0 flex-1 overflow-auto px-8 pb-12">
          <div className="mx-auto flex max-w-2xl flex-col gap-5">
            <div className="flex flex-col gap-3">
              <h1 className="type-display-lg text-ink">
                Welcome to zootr<span className="text-primary-ink">-nx</span>
              </h1>
              <StepBar step={step} />
            </div>
            <RequestProvider inline key={step}>
              {step === 0 && <GameStep icons={icons} onIcons={setIcons} />}
              {step === 1 && <WhereStep where={where} setWhere={setWhere} />}
              {step === 2 && (
                <FirstRunStep
                  draft={run}
                  onChange={(patch) => setRun((r) => ({ ...r, ...patch }))}
                />
              )}
            </RequestProvider>
            <div className="flex items-center justify-between">
              <BackButton
                step={step}
                onBack={() => setStep((s) => (s - 1) as SetupStep)}
              />
              {step < 2 && (
                <NextButton
                  step={step}
                  where={where}
                  hadTargets={hadTargets}
                  onNext={next}
                />
              )}
            </div>
            <SaveError />
          </div>
        </main>
      </RequestProvider>
    </div>
  );
}

/** Skip, in the title bar: saves the icons answer and leaves. Waits while a
 * save runs. Takes the stepper's save request. */
function SkipButton({ onSkip }: { onSkip: () => Promise<void> }) {
  const { busy, run } = useRequest();

  return (
    <GhostButton disabled={busy} onClick={() => run(onSkip)}>
      Skip
    </GhostButton>
  );
}

/** Back, off on the first step and while a save runs. Takes the stepper's
 * save request. */
function BackButton({ step, onBack }: { step: SetupStep; onBack: () => void }) {
  const { busy } = useRequest();

  return (
    <Button variant="ghost" disabled={step === 0 || busy} onClick={onBack}>
      Back
    </Button>
  );
}

/** Props for {@link NextButton}. */
interface NextButtonProps {
  step: SetupStep;
  /** The answers of the where step. */
  where: Where;
  /** Whether a target was there before the stepper opened. */
  hadTargets: boolean;
  /** Saves what the step answered and moves on. */
  onNext: () => Promise<void>;
}

/** Next, held until the step is done and saying what it waits for.
 * Subscribes to the dump and the targets, and takes the stepper's save
 * request. */
function NextButton({ step, where, hadTargets, onNext }: NextButtonProps) {
  const game = useConfig((s) => s.config.game);
  const hasTargets = useConfig((s) => s.config.targets.length > 0);

  const { busy, run } = useRequest();

  const noDump = useNoDump();

  const ready = game !== null && !noDump;
  const done = [ready, hasTargets && whereDone(where, hadTargets), false][step];
  const why = [
    "Choose your game dump first",
    "Add a target and check it, or skip its check",
  ][step];

  return (
    <WhyButton disabled={busy} why={!done && why} onClick={() => run(onNext)}>
      {busy && <Loader2 className="animate-spin" />}
      Next
    </WhyButton>
  );
}

/** Why saving failed, under the buttons. Subscribes to the stepper's save
 * request. */
function SaveError() {
  const { error } = useRequest();

  return <InlineError error={error} />;
}

/** The steps' names in a bar, the current one marked and the finished
 * ones ticked. */
function StepBar({ step }: { step: SetupStep }) {
  return (
    <ol className="flex items-center gap-2 text-[13px]">
      {STEPS.map((name, i) => (
        <li
          key={name}
          aria-current={i === step ? "step" : undefined}
          className={cn(
            "flex items-center gap-1.5 rounded-full px-3 py-1",
            i === step
              ? "bg-primary-soft font-medium text-primary-ink"
              : "text-ink-muted",
          )}
        >
          {i < step ? (
            <Check aria-hidden className="size-3.5" />
          ) : (
            <span aria-hidden>{i + 1}.</span>
          )}
          {name}
        </li>
      ))}
    </ol>
  );
}
