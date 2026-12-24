import type { Chip, DevRoom } from "@/bindings";
import { switchesOf } from "@/features/map-view/door-links";
import { dropMapPick } from "@/features/map-view/map-pick";
import { AddSwitch } from "@/features/map-view/room-card/add-switch";
import { IdleButton } from "@/features/map-view/room-card/idle-button";
import { KeyChip } from "@/features/map-view/room-card/key-chip";
import { SwitchChip } from "@/features/map-view/room-card/switch-chip";

/** Props for {@link Chips}. */
interface ChipsProps {
  map: string;
  rooms: DevRoom[];
  chips: Chip[];
  /** Whose rule it is, for the buttons' names. */
  what: string;
  /** The small-key door whose card it's in, by what a rule calls it: only
   * its links can ask its key. */
  lock?: string | null;
  /** What it says before them. */
  lead?: string;
  set: (chips: Chip[]) => void;
}

/** What a rule needs whatever else it says (draw the logic spec, 7): each
 * switch and small key a chip, with a button to add another. */
export function Chips({
  map,
  rooms,
  chips,
  what,
  lock,
  lead,
  set,
}: ChipsProps) {
  // A click asked of the map would write the chips as they were.
  const to = (next: Chip[]) => {
    dropMapPick();
    set(next);
  };
  const drop = (chip: Chip) => () => to(chips.filter((c) => c !== chip));

  return (
    <div className="mt-1 flex flex-wrap items-center gap-1">
      {lead && <span className="text-[11px] text-ink-faint">{lead}</span>}
      {chips.map((c) =>
        c.kind === "switch" ? (
          <SwitchChip
            key={c.hash}
            map={map}
            rooms={rooms}
            hash={c.hash}
            onDrop={drop(c)}
          />
        ) : (
          <KeyChip
            key={c.door}
            map={map}
            rooms={rooms}
            door={c.door}
            own={lock}
            onDrop={drop(c)}
          />
        ),
      )}
      {lock && !chips.some((c) => c.kind === "key" && c.door === lock) && (
        <IdleButton
          className="h-6 px-1.5 text-[11px]"
          onClick={() => to([...chips, { kind: "key", door: lock }])}
        >
          + Small key
        </IdleButton>
      )}
      <AddSwitch
        map={map}
        rooms={rooms}
        had={switchesOf(chips)}
        what={what}
        add={(hash) => to([...chips, { kind: "switch", hash }])}
      />
    </div>
  );
}
