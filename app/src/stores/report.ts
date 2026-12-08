import { create } from "zustand";

/** The Report a bug dialog: whether it's open and the note it holds. */
export const useReport = create<{ open: boolean; note: string }>(() => ({
  open: false,
  note: "",
}));

/** Opens the Report a bug dialog, its note starting from `note`: what
 * the player ran into, when something else knows. */
export const reportBug = (note = "") =>
  useReport.setState({ open: true, note });

/** Closes the dialog, keeping its note. */
export const closeReport = () => useReport.setState({ open: false });

/** Changes the note as the player types. */
export const setReportNote = (note: string) => useReport.setState({ note });
