import { useState } from "react";
import { type Chip, commands, type DevRoom } from "@/bindings";
import { GhostButton } from "@/components/buttons/ghost";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { OptionSelect } from "@/components/ui/option-select";
import { Chips } from "@/features/map-view/room-card/chips";
import { VIAS } from "@/features/map-view/room-card/links";
import { PickTarget } from "@/features/map-view/room-card/pick-target";
import { RuleForm } from "@/features/map-view/room-card/rule-form";
import { partLabel, roomKey } from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";
import { useShell } from "@/stores/shell";

/** Props for {@link AddLink}. */
interface AddLinkProps {
  map: string;
  /** The part it leaves from. */
  room: DevRoom;
  /** Every part on the map. */
  rooms: DevRoom[];
}

/** Brings the form into view as it opens: the map opens it too. */
const intoView = (form: HTMLLIElement | null) =>
  form?.scrollIntoView({ block: "nearest" });

/** A new link out of a part, to a room or zone of its place on this map:
 * where to, by the list or a click on the map, which way, its rule and note,
 * and whether it goes both ways. Shut until asked for. */
export function AddLink({ map, room, rooms }: AddLinkProps) {
  const adding = useShell((s) => {
    const { from, to = "" } = s.pages?.linking ?? {};
    return from === roomKey({ map, ...room }) ? to : null;
  });

  const [via, setVia] = useState("walk");
  const [both, setBoth] = useState(true);
  const [chips, setChips] = useState<Chip[]>([]);

  const targets = rooms
    .filter((r) => r.place === room.place && r !== room)
    .map((r) => ({
      id: `${r.room}:${r.part}`,
      label: partLabel(rooms, r.room, r.part),
    }));
  const to = adding || undefined;
  const [toRoom, toPart] = (to ?? "").split(":");

  const setTo = (id?: string) =>
    useShell.setPath("pages.linking", {
      from: roomKey({ map, ...room }),
      to: id,
    });

  if (adding === null)
    return (
      <li className="mt-1.5">
        <Button
          size="sm"
          variant="secondary"
          className="h-6 px-2 text-xs"
          onClick={() => setTo()}
        >
          Add a link
        </Button>
      </li>
    );

  return (
    <li ref={intoView} className="mt-1.5 rounded border border-line p-1.5">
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
      <div className="flex justify-between">
        <PickTarget
          map={map}
          take={(at) => {
            const id = `${at.room}:${at.part}`;
            if (!targets.some((t) => t.id === id))
              return "A link goes to another room or zone of this place";
            setTo(id);
          }}
        />
        <GhostButton
          className="h-6 px-1.5 text-[11px]"
          onClick={() => useShell.setPath("pages.linking", undefined)}
        >
          Don't add
        </GhostButton>
      </div>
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
            useShell.setPath("pages.linking", undefined);
            setChips([]);
          }}
        />
      )}
    </li>
  );
}
