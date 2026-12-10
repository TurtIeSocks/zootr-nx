import { ChevronDown } from "lucide-react";
import { useEffect, useState } from "react";
import { commands, type RunRow, type RunSlots } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { call, message } from "@/lib/api";
import { toast } from "@/lib/toast";
import { slotText } from "@/playthroughs/save-text";
import { load } from "@/stores/runs";

/** The radio value for no pick: the slot played longest. */
const MOST = "most";

/** Which save slot a started run's progress reads, and a menu to pick
 * another: "Showing: Slot 2 · 2:00:46 · saved Dec 10 00:01". Every slot
 * holding a save is listed. With no pick it shows the one played longest. */
export function SlotPicker({ row }: { row: RunRow }) {
  const [read, setRead] = useState<RunSlots>();
  const id = row.run.id;
  // A new row (a quit, a pick, a restore) reads the slots again.
  useEffect(() => {
    let live = true;
    call(commands.runSlots(row.run.id))
      .then((slots) => live && setRead(slots))
      .catch(() => live && setRead(undefined));
    return () => {
      live = false;
    };
  }, [row]);
  const shown = read?.slots.find((s) => s.slot === read.shown);
  if (!read || !shown) return null;
  const pick = (value: string) => {
    const slot = value === MOST ? null : Number(value);
    call(commands.runPickSlot(id, slot))
      .then(load)
      .catch((e) => toast.error(message(e)));
  };
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          variant="ghost"
          size="sm"
          className="self-start text-ink-muted tabular-nums"
        >
          Showing: {slotText(shown)}
          <ChevronDown />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        <DropdownMenuLabel>Progress reads</DropdownMenuLabel>
        <DropdownMenuRadioGroup
          value={row.run.slot == null ? MOST : String(row.run.slot)}
          onValueChange={pick}
        >
          <DropdownMenuRadioItem value={MOST}>
            The most played slot
          </DropdownMenuRadioItem>
          {read.slots.map((s) => (
            <DropdownMenuRadioItem
              key={s.slot}
              value={String(s.slot)}
              className="tabular-nums"
            >
              {slotText(s)}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
