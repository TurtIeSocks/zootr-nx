import { useEffect } from "react";
import { MeasureCard } from "@/features/measure";
import { useDev } from "@/stores/dev";
import { feed } from "@/stores/measure";

/** Measures between two places Link stood, and says which of his abilities
 * cross it. */
export function MeasureTab() {
  return (
    <>
      <WhereLinkIs />
      <MeasureCard />
    </>
  );
}

/** Hands the panel's own read of Link to the measuring tool. Shows
 * nothing. */
function WhereLinkIs() {
  const map = useDev((s) => s.game.state?.map);
  const child = useDev((s) => s.game.state?.child);
  const hereMap = useDev((s) => s.here?.map);
  const at = useDev((s) => s.here?.at);

  useEffect(() => {
    feed(
      map === undefined || child === undefined
        ? null
        : // Not read on this map yet: his place isn't known.
          {
            map,
            child,
            at: hereMap === map && at ? at : [],
            // Only the map draws where he is.
            floor: null,
            room: null,
          },
    );
  }, [map, child, hereMap, at]);

  return null;
}
