import { create } from "zustand";
import { dotPath } from "zustand-dot";
import { useConfig } from "@/stores/config";
import { useRoute } from "@/stores/route";
import { listed, useRuns } from "@/stores/runs";
import { useUi } from "@/stores/ui";

/** The setup stepper's steps, in order. */
export const STEPS = ["Your Game", "Where You Play", "First Playthrough"];

/** One of {@link STEPS}, by its place. */
export type SetupStep = 0 | 1 | 2;

/** Where the setup stands in this launch. Not saved: `ui.welcome.done`
 * says whether it was left. */
interface Setup {
  /** Whether the stepper shows, once decided. Undecided until the runs
   * are read. */
  open?: boolean;
  /** The step it opens on. */
  step: SetupStep;
  /** The playthrough the stepper made, whose Randomizer pages carry the
   * banner until it has a seed. */
  firstRun: string | null;
}

/** The setup store. */
export const useSetup = create<Setup>()(
  dotPath((): Setup => ({ step: 0, firstRun: null })),
);

/** The first step whose thing is missing, or null when nothing is. */
export function missingStep(): SetupStep | null {
  const { config } = useConfig.getState();
  if (!config.game) return 0;
  if (config.targets.length === 0) return 1;
  const { rows } = useRuns.getState();
  return listed(rows, config.dev_tools).length === 0 ? 2 : null;
}

/** Decides, once the runs are read, whether the stepper shows: when
 * something it sets up is missing and it wasn't left before. */
export function decideSetup() {
  const step = missingStep();
  useSetup.setState({ open: step !== null, step: step ?? 0 });
}

/** Opens the stepper on `step` again, for a player who left it. */
export function openSetup(step: SetupStep) {
  useSetup.setState({ open: true, step });
  useUi.setPath("welcome.done", false);
}

/** Leaves the stepper for good. */
export function leaveSetup() {
  useUi.setPath("welcome.done", true);
  useSetup.setState({ open: false });
}

/** Leaves the stepper for the Playthroughs page. */
export function skipSetup() {
  leaveSetup();
  useRoute.setState({ tab: "Play", run: null });
}
