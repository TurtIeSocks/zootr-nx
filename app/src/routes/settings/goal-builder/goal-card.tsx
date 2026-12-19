import { Pencil, Trash2 } from "lucide-react";
import type { SettingDef, ShownCard } from "@/bindings";
import { TipButton } from "@/components/tip-button";
import { Tile } from "@/features/tracker";
import { PIXELS } from "@/lib/items/layout";
import { useRun } from "@/lib/request";
import { openCard, removeCard } from "./cards";

/** Props for {@link GoalCard}. */
interface GoalCardProps {
  def: SettingDef;
  shown: ShownCard;
  /** Its place in the goal. */
  at: number;
  disabled: boolean;
}

/** One way to meet the goal: its picks' icons, its words, and what the
 * settings leave out of it, with Edit and Remove. */
export function GoalCard({ def, shown, at, disabled }: GoalCardProps) {
  const run = useRun();

  return (
    <div className="flex items-center gap-2 rounded-md border border-line p-2">
      <div className="flex min-w-0 flex-1 flex-col gap-1">
        {shown.held.length > 0 && (
          <div className="flex flex-wrap gap-0.5">
            {shown.held.map((cell) => (
              <Tile
                key={cell.label}
                cell={cell}
                size={PIXELS.Small}
                ink="text-ink"
              />
            ))}
          </div>
        )}
        <span className="text-sm">{shown.reads}</span>
        {shown.left_out.length > 0 && (
          <span className="text-warn text-xs">
            The settings leave out {shown.left_out.join(", ")}: the seed won't
            build
          </span>
        )}
      </div>
      <TipButton
        label="Edit"
        tip="Edit this goal"
        disabled={disabled}
        onClick={() => openCard(def, { at, card: shown.card })}
      >
        <Pencil />
      </TipButton>
      <TipButton
        label="Remove"
        tip="Remove this goal"
        disabled={disabled}
        onClick={() => run(() => removeCard(def, at))}
      >
        <Trash2 />
      </TipButton>
    </div>
  );
}
