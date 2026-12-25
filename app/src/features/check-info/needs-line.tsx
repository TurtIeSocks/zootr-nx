import type { Details } from "@/bindings";
import { Tip } from "@/components/tip";
import { hoverable } from "@/features/check-info/hoverable";
import { placeOf } from "@/lib/checks/way";
import { cn } from "@/lib/utils";

/** The line's words, each with whether Link meets it: the way there as
 * "Enter <room>" when it asks anything, met once every step of it is, then
 * the check's own rule. */
function wordsOf({ steps, room }: Details): [string, boolean][] {
  const way = steps.filter((s) => s.to);
  const own = steps.filter((s) => !s.to);
  const where = room ?? way.at(-1)?.to;
  const enter: [string, boolean][] =
    way.length > 0 ? [[`Enter ${where}`, way.every((s) => s.met)]] : [];
  return [...enter, ...own.map((s): [string, boolean] => [s.words, s.met])];
}

/** Props for {@link NeedsLine}. */
interface NeedsLineProps {
  details: Details;
}

/** What the check takes in one line: the room it's in to enter, and its
 * own rule. Hovering shows the way there: the steps that need something,
 * each with its words, ✗ where Link can't pass yet. */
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

  const words = wordsOf(details);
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
              {i > 0 && " and "}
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
