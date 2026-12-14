import type { Details, NeedStep } from "@/bindings";
import { Tip } from "@/components/tip";
import { hoverable } from "@/features/check-info/hoverable";
import { placeOf } from "@/lib/checks/way";
import { cn } from "@/lib/utils";

/** Each step's words once, in order, and whether Link meets every step
 * that names them. */
function wordsOf(steps: NeedStep[]) {
  const met = new Map<string, boolean>();
  for (const s of steps) met.set(s.words, (met.get(s.words) ?? true) && s.met);
  return [...met];
}

/** Props for {@link NeedsLine}. */
interface NeedsLineProps {
  details: Details;
}

/** What the check takes, its words in one line. Hovering shows the way
 * there: the steps that need something, each with its words, ✗ where Link
 * can't pass yet. */
export function NeedsLine({ details }: NeedsLineProps) {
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
  const way = (
    <ol className="space-y-1.5">
      {steps.map((s, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: the steps never reorder
        <li key={i}>
          <p className="font-semibold">{placeOf(s)}</p>
          <p className={cn(s.met && "opacity-60")}>
            <span role="img" aria-label={s.met ? "met" : "not met yet"}>
              {s.met ? "✓" : "✗"}
            </span>{" "}
            {s.words}
          </p>
        </li>
      ))}
    </ol>
  );

  return (
    <p className="mt-1 text-ink-muted">
      {label}
      <Tip tip={way} focusable wide>
        <span className={hoverable}>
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
        </span>
      </Tip>
    </p>
  );
}
