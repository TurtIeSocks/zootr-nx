import type { ReactNode } from "react";
import type { Spot } from "@/bindings";
import type { Named, Part } from "@/play/spoiler/rows";

/** Props for {@link Needs}. */
interface NeedsProps {
  /** The line's label, like "Needs" or "Missing". */
  label: string;
  parts: Part[];
  /** What shows when there are no parts. */
  empty: ReactNode;
  /** An item part with a giver, as a link to it. Without it, every item is
   * its name. */
  giver?: (part: Named & { giver: Spot }) => ReactNode;
}

const named = "font-medium text-ink";

/** A rule as one line, each item it names picked out: the Spoiler Log's
 * check detail and the Checks tab's. */
export function Needs({ label, parts, empty, giver }: NeedsProps) {
  return (
    <p className="mt-1 text-ink-muted">
      <span className="text-ink-faint">{label}: </span>
      {parts.length === 0
        ? empty
        : parts.map((p, i) =>
            "text" in p ? (
              // biome-ignore lint/suspicious/noArrayIndexKey: the parts never reorder
              <span key={i}>{p.text}</span>
            ) : p.giver && giver ? (
              // biome-ignore lint/suspicious/noArrayIndexKey: an item can repeat
              <span key={i}>{giver({ ...p, giver: p.giver })}</span>
            ) : (
              // biome-ignore lint/suspicious/noArrayIndexKey: an item can repeat
              <span key={i} className={named}>
                {p.name}
              </span>
            ),
          )}
    </p>
  );
}
