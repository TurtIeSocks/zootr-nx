import { create } from "zustand";
import { dotPath } from "zustand-dot";
import type { Finding } from "@/bindings";
import type { Draft } from "@/lib/target-draft";
import { useConfig } from "@/stores/config";
import { useRoute } from "@/stores/route";
import { listed, useRuns } from "@/stores/runs";
import { useUi } from "@/stores/ui";

/** The setup stepper's steps, in order. */
export const STEPS = ["Your Game", "Where You Play", "First Playthrough"];

/** One of {@link STEPS}, by its place. */
export type SetupStep = 0 | 1 | 2;

/** The second step's work so far, kept while the player goes back. */
export interface Where {
  /** The target's form, or null while the three choices show. */
  draft: Draft | null;
  /** What the folder pick couldn't tell, said above the form. */
  note: string;
  /** The saved name of the target this form made, once it has. */
  added: string | null;
  /** What Check found on it, until the form is edited. */
  findings: Finding[] | null;
  /** A target passed Check without a warning, or the player chose Skip
   * Check. */
  done: boolean;
}

/** Nothing chosen yet. */
export const START: Where = {
  draft: null,
  note: "",
  added: null,
  findings: null,
  done: false,
};

/** The third step's playthrough: its target, name and description. */
export interface FirstRun {
  target: string;
  name: string;
  note: string;
}

/** Where the setup stands in this launch. Not saved: `ui.welcome.done`
 * says whether it was left. The answers start again each time the stepper
 * starts, by {@link decideSetup} or {@link openSetup}. */
interface Setup {
  /** Whether the stepper shows, once decided. Undecided until the runs
   * are read. */
  open?: boolean;
  /** The step the stepper is on: the one it opens on, then wherever Next
   * and Back have taken it. */
  step: SetupStep;
  /** Whether to draw the game's own icons from the dump. */
  icons: boolean;
  /** The where step's work, kept while the step is off screen. */
  where: Where;
  /** The first playthrough's draft, kept while the step is off screen. */
  run: FirstRun;
  /** Whether a target was there when the stepper started. */
  hadTargets: boolean;
  /** The where step's Import dialog shows. Closed when the step leaves. */
  importing?: boolean;
  /** The playthrough the stepper made, whose Randomizer pages carry the
   * banner until it has a seed. */
  firstRun: string | null;
}

/** The setup store. */
export const useSetup = create<Setup>()(
  dotPath(
    (): Setup => ({
      step: 0,
      icons: true,
      where: START,
      run: { target: "", name: "", note: "" },
      hadTargets: false,
      firstRun: null,
    }),
  ),
);

/** The answers as a stepper starts: with a dump already, the icons answer is
 * what it was and a new dump defaults to Yes; nothing else is answered.
 * Whether a target was there is read now, not as steps change. */
function fresh() {
  const { game, game_assets, targets } = useConfig.getState().config;
  return {
    icons: game ? game_assets : true,
    where: START,
    run: { target: "", name: "", note: "" },
    hadTargets: targets.length > 0,
    importing: undefined,
  };
}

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
  useSetup.setState({ open: step !== null, step: step ?? 0, ...fresh() });
}

/** Opens the stepper on `step` again, for a player who left it. */
export function openSetup(step: SetupStep) {
  useSetup.setState({ open: true, step, ...fresh() });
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
