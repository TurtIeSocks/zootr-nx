import { openUrl } from "@tauri-apps/plugin-opener";
import type { Details, Row } from "@/bindings";
import { areaOf, nameOf, statusLabel } from "@/lib/checks/rows";
import { listed, placeOf } from "@/lib/checks/way";
import { buildLabelNow } from "@/stores/update";

/** Where a bug report goes: a new issue on the app's repo. */
export const ISSUES = "https://github.com/TurtIeSocks/zootr-nx/issues/new";

/** The age badge in words: "C→A", "Adult only", or either age. */
function ageText({ age, first }: Row) {
  if (first) return first === "Child" ? "C→A" : "A→C";
  return age ? `${age} only` : "Either age";
}

/** What a check's report starts with: the check, its standing, and what
 * logic says it needs and lacks. Nothing from the machine. */
export function checkNote(row: Row, details: Details | null) {
  const { spot } = row;
  const steps = details?.steps ?? [];
  const way = steps
    .map((s) => {
      const lacking = s.met ? "" : " (lacking)";
      return s.reach
        ? `${s.words}${lacking}`
        : `${placeOf(s)}: ${s.words}${lacking}`;
    })
    .join("; ");
  const lines = [
    `Check: ${nameOf(row)}`,
    `Area: ${areaOf(row)}`,
    `Holder: ${spot.holder}`,
    `Hash: ${spot.hash}`,
    `Status: ${statusLabel(row.checked ? "done" : row.status) ?? "Unknown"}`,
    `Age: ${ageText(row)}`,
    steps.length
      ? `Needs: ${listed([...new Set(steps.map((s) => s.words))])}`
      : null,
    way ? `Way: ${way}` : null,
  ];
  return lines.filter((l) => l !== null).join("\n");
}

/** GitHub turns a new issue's link away somewhere past 8 KB: an AP
 * seed's settings carry its whole slot, about 30 KB. */
const MAX_URL = 7500;

/** What a link too short for its report says instead. */
const PASTE = [
  "The report was too long for a link, so the app copied it.",
  "Please paste it here.",
];

/** Each report's form in `.github/ISSUE_TEMPLATE/`, and the field its
 * prefilled block goes in. "What happened" is never one of them: the
 * player writes that themselves. */
export const REPORT_FORMS = {
  bug: { template: "bug.yml", field: "details", title: "Bug report" },
  check: { template: "check.yml", field: "check", title: "Logic report" },
  crash: { template: "crash.yml", field: "error", title: "Crash report" },
  seed: { template: "seed.yml", field: "rescue", title: "Seed report" },
} as const;

/** The kind of report, named for the form it opens. */
export type ReportKind = keyof typeof REPORT_FORMS;

/** What a report carries. Its two texts never share a field: `note` is
 * the player's own words and `known` is what the app already saw. */
export interface Report {
  /** The player's words, for "What happened". */
  note: string;
  /** What the app saw, for the form's own field. */
  known: string;
  /** Which form opens. */
  kind: ReportKind;
}

/** A report with nothing filled in: the form opens blank. */
export const EMPTY_REPORT: Report = { note: "", known: "", kind: "bug" };

/** What the report zip's "What happened" holds: what the app saw, then
 * the player's own words. */
export function zipText({ note, known }: Report) {
  return [known, note].filter((t) => t.trim()).join("\n\n");
}

/** The issue form's link: the form for `kind`, with its fields filled in. */
function link(
  kind: ReportKind,
  title: string,
  known: string,
  note: string,
  version: string,
  page: string,
) {
  const query = new URLSearchParams({
    template: REPORT_FORMS[kind].template,
    title,
    [REPORT_FORMS[kind].field]: known,
    what: note,
    version,
    page,
  });
  return `${ISSUES}?${query}`;
}

/** The title a report gives its issue: the first line of what the app
 * saw, else of the player's words, else the form's own title. */
function titleOf({ note, known, kind }: Report) {
  const first = [known, note]
    .flatMap((t) => t.split("\n"))
    .find((l) => l.trim());
  return first ? first.trim().slice(0, 80) : REPORT_FORMS[kind].title;
}

/** A new issue's link: the form for `report.kind`, with `known` in its own
 * field and `note` in "what happened". When the link is too long for
 * `known`, `copy` holds it and the link asks for it pasted. */
export function reportUrl(report: Report, page: string, version: string) {
  const { note, known, kind } = report;
  const title = titleOf(report);
  const url = link(kind, title, known, note, version, page);
  if (url.length <= MAX_URL) return { url };
  return {
    url: link(kind, title, PASTE.join(" "), note, version, page),
    copy: known,
  };
}

/** Opens the issue `make` builds for this build in the browser, its note
 * on the clipboard first when the link can't carry it. */
export async function openIssue(
  make: (version: string) => ReturnType<typeof reportUrl>,
) {
  const { url, copy } = make(await buildLabelNow());
  if (copy !== undefined) await navigator.clipboard.writeText(copy);
  await openUrl(url);
}
