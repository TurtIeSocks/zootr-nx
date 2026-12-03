import { Navigation } from "lucide-react";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/button";
import { call } from "@/lib/api";
import { useDevView } from "@/map/dev-view";

/** Dev mode's warp to a check: Link teleported to its map, then beside
 * it. A check with no pin has none. */
export function WarpHere({ hash }: { hash: string }) {
  const { on, pinned, warping } = useDevView();
  if (!on || !warping || !pinned.has(hash)) return null;
  return (
    <div className="mt-2 flex items-center gap-2">
      <Button
        size="sm"
        variant="secondary"
        disabled={warping.busy}
        onClick={() => warping.run(() => call(commands.devWarpCheck(hash)))}
      >
        <Navigation />
        Warp here
      </Button>
      {warping.said?.ok && (
        <span className="text-ink-muted text-xs">{warping.said.text}</span>
      )}
    </div>
  );
}
