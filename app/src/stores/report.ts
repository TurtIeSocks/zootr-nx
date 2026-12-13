import { create } from "zustand";
import { dotPath } from "zustand-dot";
import {
  EMPTY_REPORT,
  openIssue,
  type Report,
  type ReportKind,
  reportUrl,
} from "@/lib/checks/report";
import { trailNow } from "@/lib/trail";

/** What the Report a bug dialog holds, and whether it's open. */
interface ReportStore extends Report {
  open: boolean;
}

/** The Report a bug dialog: whether it's open, the player's own words,
 * what the app already saw, and the form it opens. */
export const useReport = create<ReportStore>()(
  dotPath(
    (): ReportStore => ({
      open: false,
      note: "",
      known: "",
      kind: "bug",
    }),
  ),
);

/** Opens the Report a bug dialog with `known` filled in, for the form
 * `kind` opens: for failures whose logs matter (a black screen, a seed
 * that won't generate, a crash). `known` keeps its own field in the form,
 * so "What happened" stays the player's to write. */
export const reportBug = (known = "", kind: ReportKind = "bug") =>
  useReport.setState({ open: true, note: "", known, kind });

/** Closes the dialog, keeping what the player typed. */
export const closeReport = () => useReport.setState({ open: false });

/** Changes the player's own words as they type them. */
export const setReportNote = (note: string) => useReport.setState({ note });

/** The report the dialog holds. */
export const reportNow = (): Report => {
  const { note, known, kind } = useReport.getState();
  return { note, known, kind };
};

/** The page the player is on, as the breadcrumb names it. */
export const pageNow = () =>
  trailNow()
    .map((c) => c.label)
    .join(" / ");

/** Opens the issue form for `report`, with no report zip: for bugs the
 * logs don't help with. */
export const fileIssue = (report: Report = EMPTY_REPORT) =>
  openIssue((v) => reportUrl(report, pageNow(), v));
