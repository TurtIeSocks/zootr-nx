import type { ReactNode } from "react";
import type { RuleLine } from "@/bindings";
import { OpenAt } from "@/features/map-view/open-at";
import { cn } from "@/lib/utils";

/** Props for {@link RuleLineView}. */
interface RuleLineViewProps {
  line: RuleLine;
  disk: boolean;
  /** Struck through: the derived entry one of yours replaced. */
  struck?: boolean;
  /** Under the line, like its override. */
  children?: ReactNode;
}

/** One rule: what it is, its needs, why and evidence, and where it's
 * written. */
export function RuleLineView({
  line,
  disk,
  struck,
  children,
}: RuleLineViewProps) {
  const tags = [line.yours ? "yours" : "derived", line.guess && "guess"];

  return (
    <li
      className={cn("mt-1", struck && "text-ink-faint line-through")}
      data-struck={struck || undefined}
    >
      <div className="flex flex-wrap items-baseline gap-x-1.5">
        <span className="text-ink-faint">{line.what}</span>
        <span className="font-medium font-mono text-[12px] text-ink">
          {line.needs}
        </span>
        <span className="text-[11px] text-ink-faint">
          {tags.filter(Boolean).join(" · ")}
        </span>
      </div>
      {line.why && <p className="text-ink-muted text-xs">{line.why}</p>}
      {line.evidence.length > 0 && (
        <ul className="list-disc pl-4 text-[11px] text-ink-muted">
          {line.evidence.map((e) => (
            <li key={e}>{e}</li>
          ))}
        </ul>
      )}
      <OpenAt at={line.at} disk={disk} />
      {children}
    </li>
  );
}
