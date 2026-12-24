import { useState } from "react";
import { type Chip, commands, type DevRoom } from "@/bindings";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { OptionSelect } from "@/components/ui/option-select";
import { Chips } from "@/features/map-view/room-card/chips";
import { VIAS } from "@/features/map-view/room-card/links";
import { PickTarget } from "@/features/map-view/room-card/pick-target";
import { RuleForm } from "@/features/map-view/room-card/rule-form";
import { partLabel } from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";

/** Props for {@link AddLink}. */
interface AddLinkProps {
  map: string;
  /** The part it leaves from. */
  room: DevRoom;
  /** Every part on the map. */
  rooms: DevRoom[];
}

/** A new link out of a part, to a room or zone of its place on this map:
 * where to, by the list or a click on the map, which way, its rule and note,
 * and whether it goes both ways. Shut until asked for. */
export function AddLink({ map, room, rooms }: AddLinkProps) {
  const [open, setOpen] = useState(false);
  const [to, setTo] = useState<string>();
  const [via, setVia] = useState("walk");
  const [both, setBoth] = useState(true);
  const [chips, setChips] = useState<Chip[]>([]);

  const targets = rooms
    .filter((r) => r.place === room.place && r !== room)
    .map((r) => ({
      id: `${r.room}:${r.part}`,
      label: partLabel(rooms, r.room, r.part),
    }));
  const [toRoom, toPart] = (to ?? "").split(":");

  if (!room.drawn || !open)
    return (
      <li className="mt-1.5">
        <Tip tip={room.drawn ? null : "Move this place first"} wrap>
          <Button
            size="sm"
            variant="secondary"
            className="h-6 px-2 text-xs"
            disabled={!room.drawn}
            onClick={() => setOpen(true)}
          >
            Add a link
          </Button>
        </Tip>
      </li>
    );

  return (
    <li className="mt-1.5 rounded border border-line p-1.5">
      <div className="flex items-center gap-2 text-[11px]">
        <OptionSelect
          options={targets}
          value={to}
          onValueChange={setTo}
          aria-label="Where the new link goes"
          className="h-6 flex-1 text-[11px]"
        />
        <OptionSelect
          options={VIAS}
          value={via}
          onValueChange={setVia}
          aria-label="Way of the new link"
          className="h-6 w-24 text-[11px]"
        />
        {/* biome-ignore lint/a11y/noLabelWithoutControl: the checkbox inside is its control */}
        <label className="flex items-center gap-1">
          <Checkbox
            checked={both}
            aria-label="The new link goes both ways"
            onCheckedChange={(on) => setBoth(on === true)}
          />
          Both ways
        </label>
      </div>
      <PickTarget
        map={map}
        take={(at) => {
          const id = `${at.room}:${at.part}`;
          if (!targets.some((t) => t.id === id))
            return "A link goes to another room or zone of this place";
          setTo(id);
        }}
      />
      {to && (
        <Chips
          map={map}
          rooms={rooms}
          chips={chips}
          what="new link"
          set={setChips}
        />
      )}
      {to && (
        <RuleForm
          place={room.place}
          needs="always"
          why=""
          label="Needs of the new link"
          fresh
          save={async (rest, why) => {
            const at = {
              leaf: room.leaf,
              from: room.part,
              to: Number(toRoom),
              to_part: toPart ?? "a",
              via,
            };
            await call(commands.devAddLink(at, { chips, rest }, why, both));
            setOpen(false);
            setChips([]);
          }}
        />
      )}
    </li>
  );
}
