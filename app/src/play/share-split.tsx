import type { RunRow } from "@/bindings";
import { SplitButton } from "@/components/split-button";
import { SHARE_ORDER, useShareOptions } from "@/play/share-options";

/** Shares a run: its share string, seed or settings on the clipboard, or
 * the report, the mod, the save or the spoiler as a file. The one used last
 * leads. */
export function ShareSplit({ row }: { row: RunRow }) {
  const { options, lead } = useShareOptions(row);
  return (
    <SplitButton
      variant="secondary"
      options={SHARE_ORDER.map((to) => options[to])}
      lead={lead}
      more="More ways to share"
    />
  );
}
