import { useState } from "react";
import { CardField } from "@/features/targets/card-field";
import { cardFills } from "@/features/targets/targets-cards";
import { ADVANCED_FIELDS, shown } from "@/features/targets/targets-draft";
import { useDevTools } from "@/stores/config";

/** A card's Advanced section, its fields shown by the dev tools and open
 * when one of them is filled. It subscribes to the dev tools. */
export function AdvancedFields({ cardKey }: { cardKey: string }) {
  const devTools = useDevTools();

  const advanced = shown(ADVANCED_FIELDS, devTools);

  // Read once, so clearing the fields doesn't close the section on them.
  const [open] = useState(() => cardFills(cardKey, advanced));

  return (
    <details className="text-[13px]" open={open}>
      <summary className="cursor-pointer text-ink-muted">Advanced</summary>
      <div className="grid gap-4 pt-3">
        {advanced.map((field) => (
          <CardField key={field.key} cardKey={cardKey} field={field} />
        ))}
      </div>
    </details>
  );
}
