import { Check } from "lucide-react";
import type { Held, Spot, Term } from "@/bindings";
import { Tip } from "@/components/tip";
import { cn } from "@/lib/utils";
import { parts } from "@/play/spoiler/rows";

/** Props for {@link Terms}. */
interface TermsProps {
  /** The line's label, like "Needs" or "Missing". */
  label: string;
  terms: Term[];
  spots: Spot[];
  start: Held[];
}

/** Props for {@link TermText}. */
interface TermTextProps {
  term: Term;
  spots: Spot[];
  start: Held[];
}

/** One term's words, its item ids named. A met term reads quieter, with a
 * check mark. */
function TermText({ term, spots, start }: TermTextProps) {
  const text = (
    <span className={cn(term.met ? "text-ink-muted" : "font-medium text-ink")}>
      {parts(term.text, term.items, spots, start, false).map((p, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: the parts never reorder
        <span key={i}>{"text" in p ? p.text : p.name}</span>
      ))}
      {term.met && (
        <Check
          className="ml-0.5 inline size-3.5 text-primary"
          aria-label="met"
        />
      )}
    </span>
  );
  return (
    <Tip tip={term.more} focusable>
      {text}
    </Tip>
  );
}

/** A rule as terms in a line, each picked out: the Checks tab's Needs and
 * Missing. Hovering an ability word shows its own rule. */
export function Terms({ label, terms, spots, start }: TermsProps) {
  return (
    <div className="mt-1 text-ink-muted">
      <span className="text-ink-faint">{label}: </span>
      <ul className="inline">
        {terms.map((t) => (
          <li
            key={t.text}
            className="inline after:px-1.5 after:content-['·'] last:after:content-none"
          >
            <TermText term={t} spots={spots} start={start} />
          </li>
        ))}
      </ul>
    </div>
  );
}
