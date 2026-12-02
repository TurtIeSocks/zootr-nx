import { BookKey } from "lucide-react";
import { KindIcon } from "@/map/check-icons";
import { KIND_ORDER, KINDS } from "@/map/check-kinds";
import { CornerPopover } from "@/map/corner-popover";

/** The map's legend, a click away under its settings: what each pin's
 * icon means. */
export function MapLegend() {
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
    </CornerPopover>
  );
}
