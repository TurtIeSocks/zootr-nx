import { Help } from "@/components/help";
import { LiveDot } from "@/components/status-pill";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import { useLive } from "@/stores/live";

/** What the watcher is doing. */
const WATCHING = {
  Waiting: "Waiting for the game",
  Attaching: "Connecting to the game",
  Recording: "Recording",
};

/** Says what the watcher is doing, when the session falls back to autosaves, and
 * why. */
export function SourceNote() {
  const state = useLive((s) => s.status.state);
  const stated = useLive((s) =>
    "reason" in s.status ? s.status.reason : null,
  );
  const sessionReason = useLive((s) => s.session?.reason);
  const source = useLive((s) => s.session?.source);
  const unsaved = useLive((s) => s.unsaved);

  const on = state === "Recording";
  const reason = stated ?? (on && sessionReason);

  return (
    <div className="flex min-w-0 items-center gap-2">
      <LiveDot state={state} />
      <span className="font-medium text-sm">{WATCHING[state]}</span>
      <Help topic="live-status" />
      {on && source === "Saves" && <Badge variant="info">Autosaves</Badge>}
      {on && unsaved !== "" && (
        <Tip focusable tip={unsaved}>
          <Badge variant="danger">Not Saved to a File</Badge>
        </Tip>
      )}
      {reason && (
        <span className="truncate text-[13px] text-ink-faint">{reason}</span>
      )}
    </div>
  );
}
