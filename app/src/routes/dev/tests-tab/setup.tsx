import { Check, Circle, CircleAlert } from "lucide-react";
import { useMemo } from "react";
import type { Goal } from "@/bindings";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { apply } from "@/routes/dev/requests";
import { useCanSend, useDev } from "@/stores/dev";

/** No goals or holds yet. Shared, so a selector's fallback stays the same
 * array between renders. */
const NONE: never[] = [];

interface SetupProps {
  /** The setup's name. It may hold a dot, so it's never put in a path. */
  name: string;
}

/** A setup: its met goals of all, name and Apply Now, then its goals as
 * the game holds them and what to expect. */
export function Setup({ name }: SetupProps) {
  return (
    <li className="p-3">
      <div className="flex items-center gap-2">
        <SetupTally name={name} />
        <span className="min-w-0 flex-1 truncate font-medium text-[13.5px]">
          {name}
        </span>
        <ApplyNow name={name} />
      </div>
      <GoalList name={name} />
      <NoGoals name={name} />
    </li>
  );
}

/** The setup's met goals of all. */
function SetupTally({ name }: SetupProps) {
  const goals = useGoals(name);

  return <Tally goals={goals} />;
}

/** The setup's goals and what to expect, when it has either. */
function GoalList({ name }: SetupProps) {
  const expect = useDev((s) => s.tests.setups[name]?.expect);

  const goals = useGoals(name);

  if (goals.length === 0 && !expect) return null;

  return (
    <ul className="mt-2 flex flex-col gap-1 text-xs">
      {goals.map((g) => (
        <GoalLine key={g.name} goal={g} setup={name} />
      ))}
      {expect && <li className="mt-0.5 text-ink-muted">{expect}</li>}
    </ul>
  );
}

/** The note for a setup with neither goals nor an expectation. */
function NoGoals({ name }: SetupProps) {
  const expect = useDev((s) => s.tests.setups[name]?.expect);

  const goals = useGoals(name);

  if (goals.length > 0 || expect) return null;

  return (
    <p className="mt-1.5 text-ink-faint text-xs">
      No goals. Applies the spawn and items only
    </p>
  );
}

/** Applies the setup. Subscribes to whether it can send. */
function ApplyNow({ name }: { name: string }) {
  const can = useCanSend();

  return (
    <Button
      size="sm"
      variant="secondary"
      disabled={!can}
      onClick={() => void apply(name)}
    >
      Apply Now
    </Button>
  );
}

/** A setup's goals as the game holds them, or as the config writes them
 * until the game answers. */
function useGoals(name: string) {
  const lines = useDev((s) => s.tests.setups[name]?.goals) ?? NONE;
  const read = useDev((s) => s.tests.goals[name]) ?? NONE;

  return useMemo(
    () => lines.map((l, i) => read[i] ?? unread(l)),
    [lines, read],
  );
}

/** Met goals of all, green once every goal holds. A dash with none. */
function Tally({ goals }: { goals: Goal[] }) {
  const met = goals.filter((g) => g.met).length;
  const all = goals.length > 0 && met === goals.length;

  return (
    <Badge
      shape="square"
      variant={all ? "green" : "default"}
      role="img"
      aria-label={
        goals.length === 0 ? "No goals" : all ? "Goals met" : "Goals open"
      }
      className="tabular-nums"
    >
      {goals.length === 0 ? "—" : `${met}/${goals.length}`}
    </Badge>
  );
}

/** A goal: its mark, then what the game holds for it. */
function GoalLine({ goal, setup }: { goal: Goal; setup: string }) {
  return (
    <li
      className={cn(
        "type-mono flex items-start gap-1.5",
        goal.error && "text-danger-ink",
      )}
    >
      <GoalMark goal={goal} setup={setup} />
      <span className="min-w-0 break-all">
        {goal.name}={goal.want}
        {(goal.error ?? goal.now) !== null && !goal.met && (
          <span className="text-ink-faint">
            {" "}
            ({goal.error ?? `now ${goal.now}`})
          </span>
        )}
        <HeldBefore goal={goal} setup={setup} />
      </span>
    </li>
  );
}

/** A goal's mark, gold when it was met before Apply. Subscribes to whether
 * the setup held the goal before. */
function GoalMark({ goal, setup }: { goal: Goal; setup: string }) {
  const held = useDev((s) => !!s.tests.holds[setup]?.includes(goal.name));

  const early = goal.met && held;
  const Mark = goal.error ? CircleAlert : goal.met ? Check : Circle;

  return (
    <Mark
      aria-hidden
      className={cn(
        "mt-px size-3.5 shrink-0",
        goal.error
          ? "text-danger-ink"
          : goal.met
            ? early
              ? "text-gold"
              : "text-primary-ink"
            : "text-ink-faint",
      )}
    />
  );
}

/** Says a goal held before Apply. Subscribes to whether the setup held the
 * goal before. */
function HeldBefore({ goal, setup }: { goal: Goal; setup: string }) {
  const held = useDev((s) => !!s.tests.holds[setup]?.includes(goal.name));

  if (!goal.met || !held) return null;

  return <span className="text-ink-faint"> (held before Apply)</span>;
}

/** A goal line before the game has answered for it. */
function unread(line: string): Goal {
  const [name = "", ...want] = line.split("=");
  return {
    name: name.trim(),
    want: want.join("=").trim(),
    now: null,
    met: false,
    error: null,
  };
}
