import { FootHint } from "@/features/map-view/foot-hint";
import { closeSplit } from "@/features/map-view/split-tool";
import { MOD } from "@/lib/platform";
import { useShell } from "@/stores/shell";

/** How to split a zone, at the map's foot while one is being, or why the
 * line clicked doesn't. */
export function SplitHint() {
  const points = useShell((s) => s.pages?.split?.line.length);
  const refused = useShell((s) => s.pages?.split?.would?.refused);

  if (points === undefined) return null;

  const how =
    points < 2
      ? "Click points for a line across the zone."
      : `Enter splits it, ${MOD}Z takes back a point.`;

  return (
    <FootHint onEscape={closeSplit}>{refused ? `${refused}.` : how}</FootHint>
  );
}
