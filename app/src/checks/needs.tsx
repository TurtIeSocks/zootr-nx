import { ChevronRight } from "lucide-react";
import { useState } from "react";
import type { Details, NeedStep } from "@/bindings";
import { placeOf, readOf } from "@/checks/way";
import { cn } from "@/lib/utils";

/** Each step's words once, in order, and whether Link meets every step
 * that names them. */
function wordsOf(steps: NeedStep[]) {
  const met = new Map<string, boolean>();
  for (const s of steps) met.set(s.words, (met.get(s.words) ?? true) && s.met);
  return [...met];
}

/** One step's readings: one line when every age reads it alike, else a
 * line per age. */
function Readings({ step }: { step: NeedStep }) {
  const lines = step.ages.map((r) => ({
    age: r.age,
    met: r.met,
    text: readOf(r),
  }));
  const alike = lines.every(
    (l) => l.text === lines[0]?.text && l.met === lines[0]?.met,
  );
  const shown = alike ? lines.slice(0, 1) : lines;
  return (
    <ul>
      {shown.map((l) => (
        <li key={l.age} className={cn(l.met ? "text-ink-muted" : "text-ink")}>
          <span
            role="img"
            aria-label={l.met ? "met" : "not met yet"}
            className="mr-1"
          >
            {l.met ? "✓" : "✗"}
          </span>
          {!alike && (
            <span className="text-ink-faint">{l.age.toLowerCase()}: </span>
          )}
          {l.text}
        </li>
      ))}
    </ul>
  );
}

/** Props for {@link NeedsLine}. */
interface NeedsLineProps {
  details: Details;
}

/** What the check takes, its words in one line. Opening it lists the way
 * there, a step to a heading: each word with what Link holds that meets
 * it, or what he still lacks. */
export function NeedsLine({ details }: NeedsLineProps) {
  const [open, setOpen] = useState(false);
  const { steps } = details;
  const label = <span className="text-ink-faint">Needs: </span>;
  if (steps.length === 0)
    return (
      <p className="mt-1 text-ink-muted">
        {label}
        <span className="font-medium text-ink">nothing</span>
      </p>
    );
  const words = wordsOf(steps);
  return (
    <div className="mt-1 text-ink-muted">
      <button
        type="button"
        aria-expanded={open}
        className="cursor-pointer text-left"
        onClick={() => setOpen(!open)}
      >
        {label}
        {words.map(([w, met], i) => (
          <span key={w}>
            {i > 0 && (i === words.length - 1 ? " and " : ", ")}
            <span
              className={cn(met ? "text-ink-muted" : "font-medium text-ink")}
            >
              {w}
            </span>
          </span>
        ))}
        <ChevronRight
          aria-hidden
          className={cn(
            "ml-1 inline size-3.5 transition-transform",
            open && "rotate-90",
          )}
        />
      </button>
      {open && (
        <ol
          aria-label="The way there"
          className="mt-1.5 space-y-1.5 border-line border-l pl-3"
        >
          {steps.map((s, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: the steps never reorder
            <li key={i}>
              <p className="text-ink-faint text-xs">{placeOf(s)}</p>
              <div className="flex gap-2">
                <span className="whitespace-nowrap font-medium text-ink">
                  {s.words}
                </span>
                <Readings step={s} />
              </div>
            </li>
          ))}
        </ol>
      )}
    </div>
  );
}

/** Props for {@link AgesLine}. */
interface AgesLineProps {
  details: Details;
}

/** The ages that can get the check. */
export function AgesLine({ details }: AgesLineProps) {
  if (details.ages.length === 0) return null;
  return (
    <p className="mt-1 text-ink-muted">
      <span className="text-ink-faint">Age: </span>
      <span className="font-medium text-ink">
        {details.ages.map((a) => a.toLowerCase()).join(", ")}
      </span>
    </p>
  );
}
