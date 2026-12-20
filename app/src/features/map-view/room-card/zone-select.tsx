import { OptionSelect } from "@/components/ui/option-select";
import { useWrite } from "@/features/map-view/room-card/use-write";
import type { ZoneOption } from "@/features/map-view/room-card/zones-of";
import { useBusy } from "@/lib/request";

/** Props for {@link ZoneSelect}. */
interface ZoneSelectProps {
  zones: ZoneOption[];
  /** The zone it's in now. */
  value: string;
  /** What it moves: its name, for the select's label. */
  what: string;
  /** Moves it to zone `zone`. */
  move: (zone: string) => Promise<unknown>;
}

/** Which zone an entry sits in, which moves it on a pick. */
export function ZoneSelect({ zones, value, what, move }: ZoneSelectProps) {
  const busy = useBusy();
  const write = useWrite();

  if (zones.length < 2) return null;

  return (
    <OptionSelect
      options={zones}
      value={value}
      onValueChange={(zone) => zone !== value && write(() => move(zone))}
      disabled={busy}
      aria-label={`Zone of ${what}`}
      className="h-6 text-[11px]"
    />
  );
}
