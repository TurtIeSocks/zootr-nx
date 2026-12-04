import { Layers } from "lucide-react";
import type { ReactNode } from "react";
import type { CheckKind } from "@/bindings";
import { CheckboxField } from "@/components/toggle-field";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { KindIcon } from "@/map/check-icons";
import { KIND_ORDER, KINDS } from "@/map/check-kinds";
import { CornerPopover } from "@/map/corner-popover";
import { useDevView } from "@/map/dev-view";
import { RULE_LOOKS, RULE_ORDER } from "@/map/rule-looks";
import { useUi } from "@/stores/ui";

/** A kind's mark: its icon on the disc a pin draws on. */
const mark = (kind: CheckKind): ReactNode => (
  <svg viewBox="0 0 24 24" className="size-5 shrink-0" aria-hidden>
    <circle cx={12} cy={12} r={12} className="fill-ink-muted" />
    <g color="var(--color-surface)">
      <KindIcon kind={kind} x={12} y={12} size={16} />
    </g>
  </svg>
);

/** The map's check kinds, each one a layer: the icons the legend used, now
 * with a box per kind, so a kind you don't want stops getting pins. In dev
 * mode it also says what each pin's colour says of its rule. */
export function MapLayers() {
  const [hidden, setHidden] = useUi.usePath("mapHiddenKinds");
  const dev = useDevView().on;
  const show = (kind: CheckKind, on: boolean) =>
    setHidden(on ? hidden.filter((k) => k !== kind) : [...hidden, kind]);
  return (
    <CornerPopover
      Icon={Layers}
      label={
        hidden.length ? `Check layers, ${hidden.length} hidden` : "Check layers"
      }
      title="Layers"
      badge={hidden.length}
    >
      <ul className="grid grid-cols-2 gap-x-3 gap-y-1">
        {KIND_ORDER.map((k) => (
          <li key={k}>
            <CheckboxField
              className="gap-1.5 text-xs"
              checked={!hidden.includes(k)}
              onChange={(on) => show(k, on)}
              label={
                <>
                  {mark(k)}
                  {KINDS[k].label}
                </>
              }
            />
          </li>
        ))}
      </ul>
      {hidden.length > 0 && (
        <div className="flex items-center justify-between">
          <p className="text-xs text-ink-faint">
            {hidden.length} {hidden.length === 1 ? "kind" : "kinds"} hidden
          </p>
          <Button size="sm" variant="ghost" onClick={() => setHidden([])}>
            Show all
          </Button>
        </div>
      )}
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
