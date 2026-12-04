import { BookKey } from "lucide-react";
import { cn } from "@/lib/utils";
import { KindIcon } from "@/map/check-icons";
import { KIND_ORDER, KINDS } from "@/map/check-kinds";
import { CornerPopover } from "@/map/corner-popover";
import { useDevView } from "@/map/dev-view";
import { RULE_LOOKS, RULE_ORDER } from "@/map/rule-looks";

/** The map's legend, a click away under its settings: what each pin's
 * icon means, and in dev mode what each pin's colour says of its rule. */
export function MapLegend() {
  const dev = useDevView().on;
  return (
    <CornerPopover Icon={BookKey} label="Map legend" title="Icons">
      <ul className="grid grid-cols-2 gap-x-3 gap-y-1">
        {KIND_ORDER.map((k) => (
          <li key={k} className="flex items-center gap-1.5 text-xs">
            <svg viewBox="0 0 24 24" className="size-5 shrink-0" aria-hidden>
              <circle cx={12} cy={12} r={12} className="fill-ink-muted" />
              <g color="var(--color-surface)">
                <KindIcon kind={k} x={12} y={12} size={16} />
              </g>
            </svg>
            {KINDS[k].label}
          </li>
        ))}
      </ul>
      {dev && (
        <>
          <p className="mt-3 mb-1 font-medium text-xs">Rule (dev mode)</p>
          <ul className="grid grid-cols-2 gap-x-3 gap-y-1">
            {RULE_ORDER.map((r) => (
              <li key={r} className="flex items-center gap-1.5 text-xs">
                <svg
                  viewBox="0 0 24 24"
                  className={cn("size-4 shrink-0", RULE_LOOKS[r].className)}
                  aria-hidden
                >
                  <circle cx={12} cy={12} r={11} fill="currentColor" />
                </svg>
                {RULE_LOOKS[r].label}
              </li>
            ))}
          </ul>
        </>
      )}
    </CornerPopover>
  );
}
