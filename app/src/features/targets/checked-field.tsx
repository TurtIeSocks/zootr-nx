import { CardField } from "@/features/targets/card-field";
import { useCardField, useCardSaved } from "@/features/targets/targets-cards";
import type { DraftField } from "@/features/targets/targets-draft";
import { useSeeds } from "@/stores/seeds";

/** What a saved target's `key` field names that status didn't find, if
 * anything. */
function missing(key: string, appGone: boolean, dirGone: boolean) {
  if (key === "app" && appGone) return "App not found";
  if (key === "mod_dir" && dirGone) return "Mod folder not found";
  return undefined;
}

/** Props for {@link CheckedField}. */
interface CheckedFieldProps {
  cardKey: string;
  field: DraftField;
}

/** A saved target's field, warning when status didn't find what it names.
 * It subscribes to the card's name and whether it's saved, and to what
 * status found. */
export function CheckedField({ cardKey, field }: CheckedFieldProps) {
  const typed = useCardField(cardKey, "name");
  const saved = useCardSaved(cardKey);

  const name = typed.trim();

  const appGone = useSeeds(
    (s) => s.status.targets.find((t) => t.name === name)?.app === false,
  );
  const dirGone = useSeeds(
    (s) => s.status.targets.find((t) => t.name === name)?.mod_dir === false,
  );

  return (
    <CardField
      cardKey={cardKey}
      field={field}
      warn={saved ? missing(field.key, appGone, dirGone) : undefined}
    />
  );
}
