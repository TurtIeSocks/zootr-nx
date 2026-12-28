import type { HintSource } from "@/bindings";
import { Button } from "@/components/ui/button";
import { useBusy, useRun } from "@/lib/request";
import { readHint } from "@/stores/checks";
import { useReadOnly } from "@/stores/tracked";

/** "Read it", or a read hint's "Mark unread", through the request around
 * it. A hint heard in the game says so instead: its flag stays. None in
 * an agent's run. */
export function ReadButton({ hint }: { hint: HintSource }) {
  const readOnly = useReadOnly();
  const busy = useBusy();
  const run = useRun();

  if (hint.game)
    return <span className="text-ink-muted">Read in the game</span>;

  if (readOnly) return null;

  return (
    <Button
      size="sm"
      variant={hint.read ? "ghost" : "secondary"}
      disabled={busy}
      onClick={() => run(() => readHint(hint.name, !hint.read))}
    >
      {hint.read ? "Mark unread" : "Read it"}
    </Button>
  );
}
