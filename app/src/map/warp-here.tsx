import { Navigation } from "lucide-react";
import { commands } from "@/bindings";
import { SpotSplit } from "@/components/spot-split";
import { call } from "@/lib/api";
import { useDevView } from "@/map/dev-view";

/** Dev mode's warp to a check: Link teleported to its map, then to the
 * spot picked by it. A check with no pin has none. */
export function WarpHere({ hash }: { hash: string }) {
  const { on, pinned, warping } = useDevView();
  if (!on || !warping || !pinned.has(hash)) return null;
  return (
    <div className="mt-2 flex items-center gap-2">
      <SpotSplit
        label={(spot) => `Warp here · ${spot}`}
        icon={Navigation}
        why={warping.busy && "Warping…"}
        warp={(spot) =>
          warping.run(() => call(commands.devWarpCheck(hash, spot)))
        }
      />
      {warping.said?.ok && (
        <span className="text-ink-muted text-xs">{warping.said.text}</span>
      )}
    </div>
  );
}
