import { FileWarning } from "lucide-react";
import type { At } from "@/bindings";
import { Callout } from "@/components/callout";
import { OpenAt } from "@/features/map-view/open-at";
import { usePanel } from "@/features/map-view/panel-store";
import { RequestProvider } from "@/lib/request-provider";

/** Dev mode's word that a logic file on disk doesn't load: where it
 * breaks and why, with the map on the last logic that loaded. */
export function LogicBanner({ className }: { className?: string }) {
  const error = usePanel((s) => (s.dev.on ? s.dev.logic?.error : null));

  if (!error) return null;

  return (
    <div className={className}>
      <Callout tone="danger" icon={FileWarning}>
        <p className="font-medium">
          A logic file doesn't load. The map keeps the last logic that did.
        </p>
        {error.path && (
          <ErrorAt at={{ path: error.path, line: error.line ?? 1 }} />
        )}
        <p className="select-text whitespace-pre-wrap break-words font-mono text-[11.5px] text-ink-muted">
          {error.message}
        </p>
      </Callout>
    </div>
  );
}

/** Where the error is, with a button to open it when the logic is the
 * checkout's on disk. It subscribes to whether it is. */
function ErrorAt({ at }: { at: At }) {
  const disk = usePanel((s) => s.dev.logic?.disk ?? false);

  return (
    <RequestProvider>
      <OpenAt at={at} disk={disk} />
    </RequestProvider>
  );
}
