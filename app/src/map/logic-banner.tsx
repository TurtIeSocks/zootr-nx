import { FileWarning } from "lucide-react";
import { Callout } from "@/components/callout";
import { useRequestState } from "@/lib/request";
import { usePanel } from "@/map/panel-store";
import { OpenAt } from "@/map/rule-line";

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
        {acting.error && <p className="text-danger-ink">{acting.error}</p>}
      </Callout>
    </div>
  );
}
