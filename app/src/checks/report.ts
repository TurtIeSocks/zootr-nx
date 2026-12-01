import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { Details, Row } from "@/bindings";
import { areaOf, nameOf, statusLabel } from "@/checks/rows";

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

/** A new issue's link: `lines`, then the app's version and room to say
 * what happened. */
export function issueUrl(title: string, lines: string[], version: string) {
  const body = [...lines, `App version: ${version}`, "", "What happened:", ""];
  const query = new URLSearchParams({ title, body: body.join("\n") });
  return `${ISSUES}?${query}`;
}

/** Opens the issue `url` builds for the app's version in the browser. */
export async function openIssue(url: (version: string) => string) {
  const version = await getVersion().catch(() => "unknown");
  await openUrl(url(version));
}
