import { use } from "react";
import { RecentsContext } from "./color-picker.recents";
import { SwatchRow } from "./swatch-row";

/** The row of recently committed colors. Reads the recents around it. */
export function RecentSwatches({
  onPick,
}: {
  onPick: (value: string) => void;
}) {
  const { recents } = use(RecentsContext);
  return (
    <SwatchRow
      entries={recents.map((c) => ({ value: c, label: c }))}
      onPick={onPick}
      ariaLabelPrefix="recent"
      dataSlot="color-picker-recents"
    />
  );
}
