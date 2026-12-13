import { FileWarning } from "lucide-react";
import { Callout } from "@/components/callout";
import { usePanel } from "@/features/map-view/panel-store";
import { OpenAt } from "@/features/map-view/rule-line";
import { useRequestState } from "@/lib/request";

/** Dev mode's word that a logic file on disk doesn't load: where it
 * breaks and why, with the map on the last logic that loaded. */
export function LogicBanner({ className }: { className?: string }) {
  const error = usePanel((s) => (s.dev.on ? s.dev.logic?.error : null));
  const disk = usePanel((s) => s.dev.logic?.disk ?? false);
  const acting = useRequestState();
  if (!error) return null;
  return (
    <div className={className}>
      <Callout tone="danger" icon={FileWarning}>
        <p className="font-medium">
          A logic file doesn't load. The map keeps the last logic that did.
        </p>
        {error.path && (
          <OpenAt
            at={{ path: error.path, line: error.line ?? 1 }}
            disk={disk}
            acting={acting}
          />
        )}
        <p className="select-text whitespace-pre-wrap break-words font-mono text-[11.5px] text-ink-muted">
          {error.message}
        </p>
      </Callout>
    </div>
  );
}
