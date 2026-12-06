import type { AgeItems, Details, NeedStep } from "@/bindings";
import { placeOf } from "@/checks/way";
import { Tip } from "@/components/tip";
import { cn } from "@/lib/utils";

/** A hoverable line part: its dashed underline says there's more. */
const hoverable =
  "cursor-help underline decoration-dashed decoration-line-strong underline-offset-4";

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
    <table className="border-separate border-spacing-x-1.5">
      <tbody>
        {steps.map((s, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: the steps never reorder
          <tr key={i}>
            <td>{placeOf(s)}</td>
            <td aria-label={s.met ? "met" : "not met yet"}>
              {s.met ? "" : "✗"}
            </td>
            <td className="whitespace-nowrap font-medium">{s.words}</td>
          </tr>
        ))}
      </tbody>
    </table>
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

/** Props for {@link AgesLine}. */
interface AgesLineProps {
  details: Details;
}

/** The ages that can get the check. Hovering one shows, for each of the
 * check's words, the items that meet it at that age. */
export function AgesLine({ details }: AgesLineProps) {
  const { steps, ages } = details;
  if (ages.length === 0) return null;
  const tip = (age: AgeItems) => {
    const rows = new Map<string, string>();
    steps.forEach((s, i) => {
      const items = age.items[i];
      if (items && !rows.has(s.words)) rows.set(s.words, items);
    });
    if (rows.size === 0) return "Nothing to find";
    return (
      <table className="border-separate border-spacing-x-1.5">
        <tbody>
          {[...rows].map(([w, items]) => (
            <tr key={w}>
              <td className="whitespace-nowrap align-top font-medium">{w}</td>
              <td>{items}</td>
            </tr>
          ))}
        </tbody>
      </table>
    );
  };
  return (
    <p className="mt-1 text-ink-muted">
      <span className="text-ink-faint">Age: </span>
      {ages.map((a, i) => (
        <span key={a.age}>
          {i > 0 && ", "}
          <Tip tip={tip(a)} focusable wide>
            <span className={cn(hoverable, "font-medium text-ink")}>
              {a.age.toLowerCase()}
            </span>
          </Tip>
        </span>
      ))}
    </p>
  );
}
