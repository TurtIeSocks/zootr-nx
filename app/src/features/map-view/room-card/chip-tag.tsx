import { KeyRound, ToggleRight, X } from "lucide-react";
import type { Chip } from "@/bindings";
import { IdleButton } from "@/features/map-view/room-card/idle-button";

const ICON = { switch: ToggleRight, key: KeyRound };

/** Props for {@link ChipTag}. */
interface ChipTagProps {
  kind: Chip["kind"];
  /** What it says: a switch and where it is, or a small key. */
  children: string;
  /** Opens what it names, if the map has it. */
  onOpen?: () => void;
  onDrop: () => void;
}

/** A word a whole rule needs, as a chip: a click goes to what it names,
 * and its x takes it off the rule. */
export function ChipTag({ kind, children, onOpen, onDrop }: ChipTagProps) {
  const Icon = ICON[kind];

  return (
    <span
      data-chip={kind}
      className="inline-flex max-w-full items-center gap-1 rounded-full border border-line pl-2 text-[11px]"
    >
      <button
        type="button"
        className="inline-flex min-w-0 items-center gap-1 text-left enabled:hover:underline"
        disabled={!onOpen}
        onClick={onOpen}
      >
        <Icon aria-hidden className="size-3 shrink-0" />
        <span className="truncate">{children}</span>
      </button>
      <IdleButton
        icon
        className="size-5 rounded-full"
        aria-label={`Take off ${children}`}
        onClick={onDrop}
      >
        <X />
      </IdleButton>
    </span>
  );
}
