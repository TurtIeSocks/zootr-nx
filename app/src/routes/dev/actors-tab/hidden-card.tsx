import { X } from "lucide-react";
import { GhostButton, GhostIconButton } from "@/components/buttons/ghost";
import { cn } from "@/lib/utils";
import { DevCard } from "@/routes/dev/shared/cards";
import {
  type HiddenChip,
  named,
  showAll,
  showOne,
  useHiddenChips,
} from "@/routes/dev/use-live-actors";
import { send, useCanSend } from "@/stores/dev";

/** The actors hidden so far, each shown again with its ×, or all at once. */
export function HiddenCard() {
  const chips = useHiddenChips();

  if (chips.length === 0) return null;

  return (
    <DevCard title="Hidden" meta="hidden again after each load">
      <ul aria-label="Hidden actors" className="flex flex-wrap gap-1.5">
        {chips.map((chip) => (
          <li key={chip.hidden.hash}>
            <Chip {...chip} />
          </li>
        ))}
      </ul>
      <div className="mt-1.5 flex justify-end">
        <ShowAllButton />
      </div>
    </DevCard>
  );
}

function ShowAllButton() {
  const can = useCanSend();

  return (
    <GhostButton
      disabled={!can}
      onClick={() => send("hide", "show every hidden actor", showAll)}
    >
      Show All
    </GhostButton>
  );
}

/** One hidden actor, dimmed while it isn't hidden in the game now. */
function Chip({ hidden, tag, live }: HiddenChip) {
  const name = named(hidden.actor, tag);

  return (
    <span
      className={cn(
        "inline-flex items-center gap-0.5 rounded-sm bg-surface-sunken py-0.5 pl-2 text-[12px]",
        !live && "opacity-50",
      )}
    >
      {hidden.actor}
      {tag && <span className="text-ink-faint">{tag}</span>}
      <ChipButton
        name={name}
        onClick={() => send("hide", `show ${name}`, () => showOne(hidden, tag))}
      />
    </span>
  );
}

function ChipButton({ name, onClick }: { name: string; onClick: () => void }) {
  const can = useCanSend();

  return (
    <GhostIconButton
      aria-label={`Show ${name}`}
      disabled={!can}
      onClick={onClick}
    >
      <X />
    </GhostIconButton>
  );
}
