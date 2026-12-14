import { fold, visible } from "@/lib/live/rows";
import { useLive } from "@/stores/live";
import { useUi } from "@/stores/ui";

/** The lines shown, after the view and the filter, folded if folding. */
export function useShown() {
  const items = useLive((s) => s.items);
  const quiet = useUi((s) => s.live.quiet);
  const grep = useUi((s) => s.live.grep);
  const folding = useUi((s) => s.live.fold);
  const hidden = useUi((s) => s.live.hiddenKinds);

  const shown = visible(items, quiet, grep, hidden);

  return folding ? fold(shown) : shown;
}
