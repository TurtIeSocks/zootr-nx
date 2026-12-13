import type { Finding, FindingMark } from "@/bindings";

/** Each mark's sign, and its words for a screen reader. */
const SIGNS: Record<FindingMark, [string, string]> = {
  pass: ["✅", "Passed"],
  warn: ["⚠️", "Warning"],
  info: ["ℹ️", "Note"],
};

/** What Check found on a target, one sentence a line. */
export function TargetFindings({ findings }: { findings: Finding[] }) {
  return (
    <ul aria-label="Check" className="grid gap-1 text-[13px] text-ink">
      {findings.map((f) => (
        <li key={f.text} className="flex gap-2">
          <span role="img" aria-label={SIGNS[f.mark][1]}>
            {SIGNS[f.mark][0]}
          </span>
          <span>{f.text}</span>
        </li>
      ))}
    </ul>
  );
}
