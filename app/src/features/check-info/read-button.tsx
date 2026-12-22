import type { Stone } from "@/bindings";
import { Button } from "@/components/ui/button";
import { useBusy, useRun } from "@/lib/request";
import { readStone } from "@/stores/checks";
import { useReadOnly } from "@/stores/tracked";

/** "Read it", or a read stone's "Mark unread", through the request around
 * it. A stone read in the game says so instead: its flag stays. None in
 * an agent's run. */
export function ReadButton({ stone }: { stone: Stone }) {
  const readOnly = useReadOnly();
  const busy = useBusy();
  const run = useRun();

  if (stone.game)
    return <span className="text-ink-muted">Read in the game</span>;

  if (readOnly) return null;

  return (
    <Button
      size="sm"
      variant={stone.read ? "ghost" : "secondary"}
      disabled={busy}
      onClick={() => run(() => readStone(stone.name, !stone.read))}
    >
      {stone.read ? "Mark unread" : "Read it"}
    </Button>
  );
}
