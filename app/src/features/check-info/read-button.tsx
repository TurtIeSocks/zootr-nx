import type { Stone } from "@/bindings";
import { Button } from "@/components/ui/button";
import { useRequest } from "@/lib/request";
import { readStone } from "@/stores/checks";

/** "Read it", or a read stone's "Mark unread", through the request around
 * it. A stone read in the game says so instead: its flag stays. */
export function ReadButton({ stone }: { stone: Stone }) {
  const reading = useRequest();

  if (stone.game)
    return <span className="text-ink-muted">Read in the game</span>;

  return (
    <Button
      size="sm"
      variant={stone.read ? "ghost" : "secondary"}
      disabled={reading.busy}
      onClick={() => reading.run(() => readStone(stone.name, !stone.read))}
    >
      {stone.read ? "Mark unread" : "Read it"}
    </Button>
  );
}
