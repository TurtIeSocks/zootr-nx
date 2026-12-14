import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { useLive } from "@/stores/live";

/** Muted values listed in the tooltip before it gives a count. */
const MUTED_LISTED = 20;

/** How many values are muted this session, listing them on hover. */
export function MutedCount() {
  const muted = useLive((s) => s.muted);

  if (muted.length === 0) return null;

  const more = muted.length - MUTED_LISTED;

  return (
    <Tooltip>
      <TooltipTrigger asChild tabIndex={0}>
        <span className="cursor-default whitespace-nowrap text-ink-faint text-xs">
          {muted.length} muted
        </span>
      </TooltipTrigger>
      <TooltipContent className="font-mono">
        {muted.slice(0, MUTED_LISTED).map((m) => (
          <div key={m.hash}>{m.name}</div>
        ))}
        {more > 0 && <div>and {more} more</div>}
      </TooltipContent>
    </Tooltip>
  );
}
