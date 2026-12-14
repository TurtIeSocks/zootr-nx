import { TargetField } from "@/features/targets/target-field";
import { changeCard, useCardField } from "@/features/targets/targets-cards";
import type { DraftField } from "@/features/targets/targets-draft";

/** Props for {@link CardField}. */
interface CardFieldProps {
  cardKey: string;
  field: DraftField;
  /** Replaces the hint while set. */
  warn?: string;
}

/** A card's field, bound to its value in the store: the generic
 * {@link TargetField} drawn by what it holds alone, so a keystroke draws
 * this field and no other. */
export function CardField({ cardKey, field, warn }: CardFieldProps) {
  const value = useCardField(cardKey, field.key);

  return (
    <TargetField
      id={`${cardKey}-${field.key}`}
      field={field}
      value={value}
      warn={warn}
      onChange={(next) => changeCard(cardKey, { [field.key]: next })}
    />
  );
}
