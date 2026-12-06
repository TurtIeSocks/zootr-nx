import { openUrl } from "@tauri-apps/plugin-opener";
import type { Details, Row } from "@/bindings";
import { areaOf, nameOf, statusLabel } from "@/checks/rows";
import { buildLabel } from "@/stores/update";

/** Where a bug report goes: a new issue on the app's repo. */
export const ISSUES = "https://github.com/TurtIeSocks/zootr-nx/issues/new";

/** The age badge in words: "C→A", "Adult only", or either age. */
function ageText({ age, first }: Row) {
  if (first) return first === "Child" ? "C→A" : "A→C";
  return age ? `${age} only` : "Either age";
}

/** A new issue's link about one check, filled in from the detail: the
 * check, its standing, what logic says it needs and lacks, and the app's
 * version. Nothing from the machine. */
export function bugUrl(row: Row, details: Details | null, version: string) {
  const { spot } = row;
  const terms = (ts: { text: string }[]) => ts.map((t) => t.text).join(", ");
  const lacks = details?.missing.length
    ? terms(details.missing)
    : details?.ways_in
        .map((w) => `${w.from ? `from ${w.from}` : "inside"}: ${w.needs}`)
        .join("; ");
  const lines = [
    `Check: ${nameOf(row)}`,
    `Area: ${areaOf(row)}`,
    `Holder: ${spot.holder}`,
    `Hash: ${spot.hash}`,
    `Status: ${statusLabel(row.checked ? "done" : row.status) ?? "Unknown"}`,
    `Age: ${ageText(row)}`,
    details?.needs.length ? `Needs: ${terms(details.needs)}` : null,
    lacks ? `Lacks: ${lacks}` : null,
  ];
  const body = lines.filter((l) => l !== null);
  return issueUrl(`Check: ${nameOf(row)}`, body, version);
}

/** GitHub turns a new issue's link away somewhere past 8 KB: an AP
 * seed's settings carry its whole slot, about 30 KB. */
const MAX_URL = 7500;

/** What a link too short for its report says instead. */
const PASTE = [
  "The report was too long for a link, so the app copied it.",
  "Please paste it here.",
];

/** `title` and `body` as a new issue's query. */
function link(title: string, body: string[]) {
  return `${ISSUES}?${new URLSearchParams({ title, body: body.join("\n") })}`;
}

/** A new issue's link: `lines`, then the app's version and room to say
 * what happened. When that's too long for a link, `copy` holds the body
 * and the link asks for it pasted. */
export function issueUrl(title: string, lines: string[], version: string) {
  const body = [...lines, `App version: ${version}`, "", "What happened:", ""];
  const url = link(title, body);
  if (url.length <= MAX_URL) return { url };
  return { url: link(title, PASTE), copy: body.join("\n") };
}

/** Opens the issue `make` builds for this build in the browser, its body
 * on the clipboard first when the link can't carry it. */
export async function openIssue(
  make: (version: string) => ReturnType<typeof issueUrl>,
) {
  const { url, copy } = make(buildLabel());
  if (copy !== undefined) await navigator.clipboard.writeText(copy);
  await openUrl(url);
}
