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
  return (
    <div className="flex min-w-0 items-center gap-2">
      <WatchDot />
      <WatchWords />
      <Help topic="live-status" />
      <AutosaveBadge />
      <UnsavedBadge />
      <Reason />
    </div>
  );
}

/** The dot for the watcher's state. */
function WatchDot() {
  const state = useLive((s) => s.status.state);

  return <LiveDot state={state} />;
}

/** The watcher's state in words. */
function WatchWords() {
  const state = useLive((s) => s.status.state);

  return <span className="font-medium text-sm">{WATCHING[state]}</span>;
}

/** Says the session fell back to autosaves, while recording. */
function AutosaveBadge() {
  const on = useLive((s) => s.status.state === "Recording");
  const source = useLive((s) => s.session?.source);

  if (!on || source !== "Saves") return null;

  return <Badge variant="info">Autosaves</Badge>;
}

/** Says the log isn't saved to a file, while recording. */
function UnsavedBadge() {
  const on = useLive((s) => s.status.state === "Recording");
  const unsaved = useLive((s) => s.unsaved);

  if (!on || unsaved === "") return null;

  return (
    <Tip focusable tip={unsaved}>
      <Badge variant="danger">Not Saved to a File</Badge>
    </Tip>
  );
}

/** Why the watcher is where it is: the status's own reason, or the
 * session's while recording. */
function Reason() {
  const on = useLive((s) => s.status.state === "Recording");
  const stated = useLive((s) =>
    "reason" in s.status ? s.status.reason : null,
  );
  const sessionReason = useLive((s) => s.session?.reason);

  const reason = stated ?? (on && sessionReason);

  if (!reason) return null;

  return <span className="truncate text-[13px] text-ink-faint">{reason}</span>;
}
