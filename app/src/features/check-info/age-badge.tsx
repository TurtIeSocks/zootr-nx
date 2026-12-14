import type { Age } from "@/bindings";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";

/** Props for {@link AgeBadge}. */
interface AgeBadgeProps {
  age: Age | null;
  /** The other age, when Link must do something as it first. */
  first: Age | null;
}

/** C or A on a check only one age can get, or "C→A" (child first, then
 * adult) or "A→C" when it needs the other age first. */
export function AgeBadge({ age, first }: AgeBadgeProps) {
  if (first) {
    const then = first === "Child" ? "Adult" : "Child";
    const as = first === "Child" ? "a child" : "an adult";
    return (
      <Tip tip={`Needs something done as ${as} first`} focusable>
        <Badge shape="square">
          <span aria-hidden>{`${first[0]}→${then[0]}`}</span>
          <span className="sr-only">
            {first} first, then {then.toLowerCase()}
          </span>
        </Badge>
      </Tip>
    );
  }

  if (!age) return null;

  return (
    <Tip tip={`Only ${age.toLowerCase()} Link can get this`} focusable>
      <Badge shape="square">
        <span aria-hidden>{age[0]}</span>
        <span className="sr-only">{age} only</span>
      </Badge>
    </Tip>
  );
}
