import { ChevronDown } from "lucide-react";
import { useEffect, useState } from "react";
import { commands, type RunRow, type RunSlots } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { slotText } from "@/features/runs";
import { call, message } from "@/lib/api";
import { toast } from "@/lib/toast";
import { cn } from "@/lib/utils";
import { load as loadChecks } from "@/stores/checks";
import { load as loadItems } from "@/stores/items";
import { load as loadRuns } from "@/stores/runs";

/** The radio value for the latest slot. */
const LATEST = "latest";

/** Reads every view of the run again: its progress, Checks and items. */
const reload = () => Promise.all([loadRuns(), loadChecks(), loadItems()]);

/** The one place a started run's page picks the save it shows. Latest,
 * the slot the game wrote last, is the default and the run's real state:
 * the autosave moves from slot to slot. An earlier slot is only viewed,
 * for the page's progress, Checks and items, until the page closes. */
export function SlotPicker({ row }: { row: RunRow }) {
  const [read, setRead] = useState<RunSlots>();
  // biome-ignore lint/plugin: it holds the slot just picked, and the menu's content that shows it unmounts on close, so it can't live there.
  const [view, setView] = useState<number | null>(null);

  const id = row.run.id;
  const latest = read?.slots.find((s) => s.slot === read.latest);
  const shown = read?.slots.find((s) => s.slot === read.shown);

  // A new row (a quit, a view, a restore) reads the slots again.
  useEffect(() => {
    let live = true;
    call(commands.runSlots(row.run.id))
      .then((slots) => live && setRead(slots))
      .catch(() => live && setRead(undefined));
    return () => {
      live = false;
    };
  }, [row]);
  // Leaving the page shows the latest again everywhere else.
  useEffect(
    () => () => {
      void commands.runViewSlot(id, null);
    },
    [id],
  );

  if (!read || !latest || !shown) return null;

  const viewing = shown.slot !== latest.slot;
  const earlier = read.slots
    .filter((s) => s.slot !== latest.slot)
    .sort((a, b) => b.saved - a.saved);
  const pick = (value: string) => {
    const slot = value === LATEST ? null : Number(value);
    setView(slot);
    commands
      .runViewSlot(id, slot)
      .then(reload)
      .catch((e) => toast.error(message(e)));
  };

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <GhostButton
          className={cn(
            "tabular-nums",
            viewing && "bg-gold-soft text-gold-ink",
          )}
        >
          {viewing
            ? `Viewing an earlier save: ${slotText(shown)}`
            : `Latest: ${slotText(latest)}`}
          <ChevronDown />
        </GhostButton>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        <DropdownMenuRadioGroup
          value={view === null || !viewing ? LATEST : String(view)}
          onValueChange={pick}
        >
          <DropdownMenuRadioItem value={LATEST} className="tabular-nums">
            Latest · {slotText(latest)}
          </DropdownMenuRadioItem>
          {earlier.length > 0 && (
            <>
              <DropdownMenuSeparator />
              <DropdownMenuLabel>Earlier saves, to view</DropdownMenuLabel>
              {earlier.map((s) => (
                <DropdownMenuRadioItem
                  key={s.slot}
                  value={String(s.slot)}
                  className="tabular-nums"
                >
                  {slotText(s)}
                </DropdownMenuRadioItem>
              ))}
            </>
          )}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
