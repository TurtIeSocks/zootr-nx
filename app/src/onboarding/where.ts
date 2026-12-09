import type { Finding } from "@/bindings";
import type { Draft } from "@/settings/targets-draft";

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

/** Whether the step is done: a target passed Check or its check was
 * skipped, or one was saved before the stepper opened. */
export const whereDone = (where: Where, hadTargets: boolean) =>
  hadTargets || where.done;

/** Whether `findings` hold no warning. */
export const clean = (findings: Finding[]) =>
  !findings.some((f) => f.mark === "warn");
