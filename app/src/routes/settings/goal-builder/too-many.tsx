import type { SettingDef } from "@/bindings";
import { Button } from "@/components/ui/button";
import { EMPTY, openCard } from "./cards";

/** Props for {@link TooMany}. */
interface TooManyProps {
  def: SettingDef;
  reads: string;
  /** Why the cards can't show it. */
  why: string;
  disabled: boolean;
}

/** A goal the cards can't show, read-only, and Rebuild, which starts it
 * again from one empty card. */
export function TooMany({ def, reads, why, disabled }: TooManyProps) {
  return (
    <div className="flex flex-col gap-1.5 rounded-md border border-line p-2">
      <span className="text-sm">{reads}</span>
      <span className="text-ink-muted text-xs">{why}</span>
      <Button
        variant="secondary"
        size="sm"
        className="self-start"
        disabled={disabled}
        onClick={() => openCard(def, { at: "rebuild", card: EMPTY })}
      >
        Rebuild
      </Button>
    </div>
  );
}
