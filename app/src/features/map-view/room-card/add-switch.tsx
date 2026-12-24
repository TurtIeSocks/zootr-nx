import type { DevRoom } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { OptionSelect } from "@/components/ui/option-select";
import { askMap, dropMapPick } from "@/features/map-view/map-pick";
import { IdleButton } from "@/features/map-view/room-card/idle-button";
import { useAskId } from "@/features/map-view/room-card/use-ask-id";
import { partLabel } from "@/features/map-view/rooms-data";
import { useShell } from "@/stores/shell";

/** Props for {@link AddSwitch}. */
interface AddSwitchProps {
  map: string;
  rooms: DevRoom[];
  /** The switches the rule has. */
  had: number[];
  /** Whose rule it is. */
  what: string;
  add: (hash: number) => void;
}

/** Adds a switch to a rule: a click on it on the map, on any floor, or a
 * pick from the list by room, both while it asks. A switch logic has no
 * entry for can't be picked, and it says so. It subscribes to whether it's
 * the one asking. */
export function AddSwitch({ map, rooms, had, what, add }: AddSwitchProps) {
  const asker = useShell((s) => s.pages?.mapPick?.by);

  const id = useAskId();

  if (asker !== id)
    return (
      <IdleButton
        className="h-6 px-1.5 text-[11px]"
        aria-label={`Add a switch to the ${what}`}
        onClick={() =>
          askMap({
            map,
            by: id,
            want: "switch",
            take: (hash) => {
              if (had.includes(hash)) return "The rule asks that one already";
              add(hash);
            },
          })
        }
      >
        + Switch
      </IdleButton>
    );

  return (
    <span className="flex w-full flex-wrap items-center gap-1">
      <OptionSelect
        options={[...rooms]
          .sort((a, b) => a.room - b.room)
          .flatMap((r) =>
            r.switches
              .filter((s) => !had.includes(s.hash))
              .map((s) => ({
                id: `${s.hash}`,
                label: `${partLabel(rooms, r.room, r.part)} · ${s.name}`,
              })),
          )}
        value={undefined}
        onValueChange={(hash) => {
          dropMapPick(id);
          add(Number(hash));
        }}
        aria-label={`Switch for the ${what}`}
        className="h-6 min-w-0 flex-1 text-[11px]"
      />
      <GhostButton
        className="h-6 px-1.5 text-[11px]"
        onClick={() => dropMapPick(id)}
      >
        Cancel
      </GhostButton>
      <span className="w-full text-[11px] text-ink-faint">
        Click it on the map, or pick it by room. Only a switch logic has an
        entry for can be picked.
      </span>
    </span>
  );
}
