import { openUrl } from "@tauri-apps/plugin-opener";
import type { Details, Row } from "@/bindings";
import { areaOf, nameOf, statusLabel } from "@/checks/rows";
import { listed, placeOf } from "@/checks/way";
import { buildLabel } from "@/stores/update";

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

/** The issue form's link: the form named by `.github/ISSUE_TEMPLATE/bug.yml`
 * with its fields filled in. */
function link(title: string, what: string, version: string, page: string) {
  const query = new URLSearchParams({
    template: "bug.yml",
    title,
    what,
    version,
    page,
  });
  return `${ISSUES}?${query}`;
}

/** The title a note gives its issue: its first line. */
function titleOf(note: string) {
  const first = note.split("\n").find((l) => l.trim()) ?? "";
  return first ? first.trim().slice(0, 80) : "Bug report";
}

/** A new issue's link: the form with `note` in "what happened". When
 * that's too long for a link, `copy` holds the note and the link asks for
 * it pasted. */
export function reportUrl(note: string, page: string, version: string) {
  const title = titleOf(note);
  const url = link(title, note, version, page);
  if (url.length <= MAX_URL) return { url };
  return { url: link(title, PASTE.join(" "), version, page), copy: note };
}

/** Opens the issue `make` builds for this build in the browser, its note
 * on the clipboard first when the link can't carry it. */
export async function openIssue(
  make: (version: string) => ReturnType<typeof reportUrl>,
) {
  const { url, copy } = make(buildLabel());
  if (copy !== undefined) await navigator.clipboard.writeText(copy);
  await openUrl(url);
}
