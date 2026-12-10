import { create } from "zustand";
import { openIssue, reportUrl } from "@/checks/report";
import { trailNow } from "@/shell/trail";

/** The Report a bug dialog: whether it's open and the note it holds. */
export const useReport = create<{ open: boolean; note: string }>(() => ({
  open: false,
  note: "",
}));

/** Opens the Report a bug dialog, its note starting from `note`: what
 * the player ran into, when something else knows. For failures whose
 * logs matter (a black screen, a seed that won't generate, a crash). */
export const reportBug = (note = "") =>
  useReport.setState({ open: true, note });

/** Closes the dialog, keeping its note. */
export const closeReport = () => useReport.setState({ open: false });

/** Changes the note as the player types. */
export const setReportNote = (note: string) => useReport.setState({ note });

/** The page the player is on, as the breadcrumb names it. */
export const pageNow = () =>
  trailNow()
    .map((c) => c.label)
    .join(" / ");

/** Opens the bug issue form, filled in with `note` and the page, with no
 * report zip: for bugs the logs don't help with. */
export const fileIssue = (note = "") =>
  openIssue((v) => reportUrl(note, pageNow(), v));
