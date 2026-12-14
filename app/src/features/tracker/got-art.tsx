import { Globe, Snowflake } from "lucide-react";
import type { Got } from "@/bindings";
import { ItemIcon } from "@/features/tracker/item-icon";

/** What Link found: the Items grid's art, the snowflake for a trap, the
 * globe for another player's item. */
export function GotArt({ got }: { got: Got }) {
  if (got.kind === "trap") {
    return <Snowflake aria-label="Ice trap" className="size-4 text-ink" />;
  }

  if (got.kind === "elsewhere") {
    return (
      <Globe
        aria-label="Another player's item"
        className="size-4 text-ap-ink"
      />
    );
  }

  return <ItemIcon icon={got.icon} glyph={got.glyph} ink="text-ink" />;
}
