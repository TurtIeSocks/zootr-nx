import { Check, Loader2 } from "lucide-react";
import { GhostButton } from "@/components/buttons/ghost";
import { InlineError } from "@/components/callout";
import { Button } from "@/components/ui/button";
import { WhyButton } from "@/components/why-button";
import { FirstRunStep } from "@/features/onboarding/first-run-step";
import { GameStep } from "@/features/onboarding/game-step";
import { WhereStep } from "@/features/onboarding/where-step";
import { MAC } from "@/lib/platform";
import { useBusy, useRequestError, useRun } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { cn } from "@/lib/utils";
import { saveConfig, useConfig } from "@/stores/config";
import { useNoDump, useSeeds } from "@/stores/seeds";
import { type SetupStep, STEPS, skipSetup, useSetup } from "@/stores/setup";

/** The first launch's stepper: the game dump and icons, where you play, and
 * the first playthrough. Next waits until a step is done, Back keeps what
 * was answered, and Skip leaves for the Playthroughs page. */
export function Setup() {
  /** Saves the icons answer once there is a dump to read them from. */
  const saveIcons = async () => {
    const { game, game_assets } = useConfig.getState().config;
    const ready = game !== null && useSeeds.getState().status.game;
    if (ready && useSetup.getState().icons !== game_assets)
      await saveConfig({ game_assets: useSetup.getState().icons });
  };
  const next = async () => {
    await saveIcons();
    useSetup.setState((s) => ({ step: Math.min(s.step + 1, 2) as SetupStep }));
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
              <ol className="flex items-center gap-2 text-[13px]">
                {STEPS.map((name, i) => (
                  <StepMark key={name} name={name} at={i} />
                ))}
              </ol>
            </div>
            <Steps />
            <div className="flex items-center justify-between">
              <BackButton />
              <NextButton onNext={next} />
            </div>
            <SaveError />
          </div>
        </main>
      </RequestProvider>
    </div>
  );
}

/** The step the stepper is on, in its own request. Subscribes to the step. */
function Steps() {
  const step = useSetup((s) => s.step);

  return (
    <RequestProvider inline key={step}>
      {step === 0 && <GameStep />}
      {step === 1 && <WhereStep />}
      {step === 2 && <FirstRunStep />}
    </RequestProvider>
  );
}

/** Skip, in the title bar: saves the icons answer and leaves. Waits while a
 * save runs. Takes the stepper's save request. */
function SkipButton({ onSkip }: { onSkip: () => Promise<void> }) {
  const busy = useBusy();
  const run = useRun();

  return (
    <GhostButton disabled={busy} onClick={() => run(onSkip)}>
      Skip
    </GhostButton>
  );
}

/** Back, off on the first step and while a save runs. Subscribes to the
 * step, and takes the stepper's save request. */
function BackButton() {
  const step = useSetup((s) => s.step);

  const busy = useBusy();

  return (
    <Button
      variant="ghost"
      disabled={step === 0 || busy}
      onClick={() =>
        useSetup.setState((s) => ({ step: (s.step - 1) as SetupStep }))
      }
    >
      Back
    </Button>
  );
}

/** Next, held until the step is done and saying what it waits for. Gone on
 * the last step. Subscribes to the step, the where step's answer, the dump
 * and the targets, and takes the stepper's save request. */
function NextButton({ onNext }: { onNext: () => Promise<void> }) {
  const step = useSetup((s) => s.step);
  const whereDone = useSetup((s) => s.hadTargets || s.where.done);
  const game = useConfig((s) => s.config.game);
  const hasTargets = useConfig((s) => s.config.targets.length > 0);

  const busy = useBusy();
  const run = useRun();

  const noDump = useNoDump();

  if (step === 2) return null;

  const ready = game !== null && !noDump;
  const done = [ready, hasTargets && whereDone][step];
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
  const error = useRequestError();

  return <InlineError error={error} />;
}

/** One step's name, marked while it is the current one and ticked once it is
 * done. Subscribes to the step. */
function StepMark({ name, at }: { name: string; at: number }) {
  const step = useSetup((s) => s.step);

  return (
    <li
      aria-current={at === step ? "step" : undefined}
      className={cn(
        "flex items-center gap-1.5 rounded-full px-3 py-1",
        at === step
          ? "bg-primary-soft font-medium text-primary-ink"
          : "text-ink-muted",
      )}
    >
      {at < step ? (
        <Check aria-hidden className="size-3.5" />
      ) : (
        <span aria-hidden>{at + 1}.</span>
      )}
      {name}
    </li>
  );
}
