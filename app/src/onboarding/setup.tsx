import { Check, Loader2 } from "lucide-react";
import { useRef, useState } from "react";
import { InlineError } from "@/components/callout";
import { Button } from "@/components/ui/button";
import { WhyButton } from "@/components/why-button";
import { MAC } from "@/lib/platform";
import { useRequestState } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { cn } from "@/lib/utils";
import { FirstRunStep } from "@/onboarding/first-run-step";
import { GameStep } from "@/onboarding/game-step";
import { START, whereDone } from "@/onboarding/where";
import { WhereStep } from "@/onboarding/where-step";
import type { RunDraft } from "@/playthroughs/run-draft";
import { saveConfig, useConfig } from "@/stores/config";
import { useNoDump } from "@/stores/seeds";
import { type SetupStep, STEPS, skipSetup, useSetup } from "@/stores/setup";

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

/** The first launch's stepper: the game dump and icons, where you play, and
 * the first playthrough. Next waits until a step is done, Back keeps what
 * was answered, and Skip leaves for the Playthroughs page. */
export function Setup() {
  const [game] = useConfig.usePath("config.game");
  const [assets] = useConfig.usePath("config.game_assets");
  const [targets] = useConfig.usePath("config.targets");
  const noDump = useNoDump();
  const ready = game !== null && !noDump;
  const [step, setStep] = useState(() => useSetup.getState().step);
  // With a dump already, the answer is what it was; a new dump defaults to Yes.
  const [icons, setIcons] = useState(() => (game ? assets : true));
  const [where, setWhere] = useState(START);
  const [run, setRun] = useState<RunDraft>({ target: "", name: "", note: "" });
  const hadTargets = useRef(targets.length > 0).current;
  const save = useRequestState({ inline: true });

  const done = [
    ready,
    targets.length > 0 && whereDone(where, hadTargets),
    false,
  ][step];
  const why = [
    "Choose your game dump first",
    "Add a target and check it, or skip its check",
  ][step];
  /** Saves the icons answer once there is a dump to read them from. */
  const saveIcons = async () => {
    if (ready && icons !== assets) await saveConfig({ game_assets: icons });
  };
  const next = () =>
    save.run(async () => {
      await saveIcons();
      setStep((s) => Math.min(s + 1, 2) as SetupStep);
    });
  const skip = () =>
    save.run(async () => {
      await saveIcons();
      skipSetup();
    });

  return (
    <div className="flex h-full flex-col bg-canvas">
      <div
        data-tauri-drag-region
        className={cn(
          "flex h-(--titlebar) shrink-0 items-center px-4",
          MAC ? "justify-end" : "justify-between",
        )}
      >
        <Button variant="ghost" size="sm" disabled={save.busy} onClick={skip}>
          Skip
        </Button>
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
            <Button
              variant="ghost"
              size="lg"
              disabled={step === 0 || save.busy}
              onClick={() => setStep((s) => (s - 1) as SetupStep)}
            >
              Back
            </Button>
            {step < 2 && (
              <WhyButton
                size="lg"
                disabled={save.busy}
                why={!done && why}
                onClick={next}
              >
                {save.busy && <Loader2 className="animate-spin" />}
                Next
              </WhyButton>
            )}
          </div>
          <InlineError error={save.error} />
        </div>
      </main>
    </div>
  );
}
