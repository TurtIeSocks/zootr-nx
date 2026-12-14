import type { AgeItems, Details } from "@/bindings";
import { Tip } from "@/components/tip";
import { hoverable } from "@/features/check-info/hoverable";
import { cn } from "@/lib/utils";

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
      <ol className="space-y-1.5">
        {[...rows].map(([w, items]) => (
          <li key={w}>
            <p className="font-semibold">{w}</p>
            <p>{items}</p>
          </li>
        ))}
      </ol>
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
