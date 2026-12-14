import { Check } from "lucide-react";
import { Fragment, type ReactNode } from "react";
import type { RunRow } from "@/bindings";
import { Tip } from "@/components/tip";
import { useRunSource } from "@/features/generate";
import { dayOf, when } from "@/lib/format";
import { cn } from "@/lib/utils";
import { useSeeds } from "@/stores/seeds";

/** Where a step stands. */
type StepState = "done" | "now" | "next";

/** One of the three steps every playthrough walks. */
interface StepView {
  name: string;
  state: StepState;
  /** A quiet word after its name. */
  small?: string;
  tip?: ReactNode;
}

/** How long run `id`'s seed took to build, when this session built it. */
function useBuiltIn(id: string): number | undefined {
  return useSeeds((s) =>
    s.steps?.of?.run === id && s.steps.end?.kind === "done"
      ? s.steps.secs
      : undefined,
  );
}

/** Props for {@link RunSteps}. */
interface RunStepsProps {
  row: RunRow;
}

/** Settings, Generate, Play: done, now or next, by the run's state. The
 * Settings step says where its settings came from, and the Generate step
 * when its seed was made and how long it took. */
export function RunSteps({ row }: RunStepsProps) {
  const { from: source } = useRunSource();

  const from =
    row.run.kind.type === "ap" ? "from its slot file" : `from ${source}`;

  const secs = useBuiltIn(row.run.id);

  const seed = row.seed;
  const took = secs === undefined ? "" : `, ${secs.toFixed(1)} s`;
  const steps: StepView[] = [
    { name: "Settings", state: "done", small: seed ? undefined : from },
    seed
      ? {
          name: "Generate",
          state: "done",
          small: `${dayOf(seed.time)}${took}`,
          tip: `Generated ${when(seed.time)}${secs === undefined ? "" : ` in ${secs.toFixed(1)} s`}`,
        }
      : { name: "Generate", state: "now" },
    { name: "Play", state: seed ? "now" : "next" },
  ];

  return (
    <ol aria-label="Steps" className="flex items-center gap-2 text-[13px]">
      {steps.map((s, i) => (
        <Fragment key={s.name}>
          {i > 0 && (
            <li
              aria-hidden
              className={cn(
                "h-[1.5px] min-w-4 max-w-16 flex-1 rounded-[1px] bg-line-strong",
                steps[i - 1]?.state === "done" && "bg-primary opacity-50",
              )}
            />
          )}
          <Step step={s} n={i + 1} />
        </Fragment>
      ))}
    </ol>
  );
}

/** One step: its number or a check, its name and its quiet word. */
function Step({ step, n }: { step: StepView; n: number }) {
  const { name, state, small, tip } = step;

  return (
    <Tip focusable={!!tip} tip={tip}>
      <li
        data-state={state}
        aria-current={state === "now" ? "step" : undefined}
        className={cn(
          "inline-flex items-center gap-2 whitespace-nowrap text-ink-faint",
          state === "done" && "text-ink-muted",
          state === "now" && "font-medium text-ink",
        )}
      >
        <span
          className={cn(
            "grid size-[22px] place-items-center rounded-full font-semibold text-[11.5px] shadow-[inset_0_0_0_1.5px_var(--line-strong)]",
            state === "done" && "bg-primary-soft text-primary-ink shadow-none",
            state === "now" &&
              "bg-primary text-on-primary shadow-[0_0_0_4px_var(--primary-soft)]",
          )}
        >
          {state === "done" ? (
            <Check aria-label="Done" className="size-[13px] stroke-[2.5]" />
          ) : (
            n
          )}
        </span>
        {name}
        {small && (
          <small className="font-normal text-[12px] text-ink-faint">
            {small}
          </small>
        )}
      </li>
    </Tip>
  );
}
