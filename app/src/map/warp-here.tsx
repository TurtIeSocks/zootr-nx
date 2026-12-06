import { Navigation } from "lucide-react";
import { commands } from "@/bindings";
import { InlineError } from "@/components/callout";
import { SpotSplit } from "@/components/spot-split";
import { call } from "@/lib/api";
import { usePanel } from "@/map/panel-store";

/** Dev mode's warp to a check: Link teleported to its map, then to the
 * spot picked by it, and what came of it or why it failed. A check with no
 * pin has none. */
export function WarpHere({ hash }: { hash: string }) {
  const pinned = usePanel((s) => s.dev.on && s.dev.pinned.has(hash));
  const warping = usePanel((s) => s.dev.warping);
  if (!pinned || !warping) return null;
  return (
    <div className="mt-2">
      <div className="flex items-center gap-2">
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
      <InlineError error={warping.error} className="mt-1.5" />
    </div>
  );
}
