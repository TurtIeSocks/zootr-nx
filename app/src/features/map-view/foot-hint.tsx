import { GLASS } from "@/features/map-view/glass";
import { usePutAway } from "@/features/map-view/use-put-away";
import { cn } from "@/lib/utils";

/** Props for {@link FootHint}. */
interface FootHintProps {
  children: string;
  /** What Escape does: module level, so the key stays bound. */
  onEscape: () => void;
}

/** How to use what takes the map's clicks, at the map's foot, which Escape
 * puts away: a card would lie over the rooms it asks a click on. */
export function FootHint({ children, onEscape }: FootHintProps) {
  usePutAway(onEscape);

  return (
    <p
      role="status"
      className={cn(
        GLASS,
        "whitespace-nowrap rounded-full px-3 py-1 text-ink text-xs",
      )}
    >
      {children} Escape stops.
    </p>
  );
}
