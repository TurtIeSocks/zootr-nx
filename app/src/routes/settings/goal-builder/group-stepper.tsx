import { Minus, Plus } from "lucide-react";
import type { GoalStep, SettingDef } from "@/bindings";
import { GhostIconButton } from "@/components/buttons/ghost";
import { useShell } from "@/stores/shell";
import { StepCount } from "./step-count";

/** Props for {@link GroupStepper}. */
interface GroupStepperProps {
  def: SettingDef;
  step: GoalStep;
}

/** What each group is called in a stepper. */
const NAMES: Record<string, string> = {
  rewards: "Stones and Medallions",
  medallions: "Medallions",
  stones: "Stones",
  songs: "Songs",
  bosses: "Bosses",
};

/** The open card's count for `step`'s group, read at the moment of a
 * click. */
const countNow = (def: SettingDef, step: GoalStep) =>
  useShell.getState().settings?.goal?.[def.id]?.edit?.card.groups[step.group] ??
  0;

/** Moves the open card's count for `step`'s group by `by`, kept between 0
 * and the group's size. */
const move = (def: SettingDef, step: GoalStep, by: number) =>
  useShell.setPath(
    `settings.goal.${def.id}.edit.card.groups.${step.group}`,
    Math.min(step.of, Math.max(0, countNow(def, step) + by)),
  );

/** "Any N of M" for a group, over its section: on top of the clicks, any
 * N of the whole group. 0 is off. */
export function GroupStepper({ def, step }: GroupStepperProps) {
  const name = NAMES[step.group] ?? step.group;

  return (
    <div className="mb-1 flex items-center gap-1 text-ink-muted text-xs">
      <span>Any</span>
      <GhostIconButton
        aria-label={`Fewer ${name}`}
        onClick={() => move(def, step, -1)}
      >
        <Minus />
      </GhostIconButton>
      <StepCount def={def} group={step.group} />
      <GhostIconButton
        aria-label={`More ${name}`}
        onClick={() => move(def, step, 1)}
      >
        <Plus />
      </GhostIconButton>
      <span>
        of {step.of} {name}
      </span>
    </div>
  );
}
