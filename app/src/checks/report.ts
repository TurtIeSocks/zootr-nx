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
    `App version: ${version}`,
    "",
    "What happened:",
    "",
  ];
  const body = lines.filter((l) => l !== null);
  const query = new URLSearchParams({
    title: `Check: ${nameOf(row)}`,
    body: body.join("\n"),
  });
  return `${ISSUES}?${query}`;
}
