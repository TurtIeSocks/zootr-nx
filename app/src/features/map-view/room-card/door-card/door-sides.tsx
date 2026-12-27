import {
  commands,
  type DevRoom,
  type LinkLine,
  type RoomDoor,
} from "@/bindings";
import { Checkbox } from "@/components/ui/checkbox";
import { atOf } from "@/features/map-view/room-card/links";
import { useWrite } from "@/features/map-view/room-card/use-write";
import { partLabel } from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";

/** Props for {@link DoorSides}. */
interface DoorSidesProps {
  door: RoomDoor;
  rooms: DevRoom[];
  /** Its links from its first side and back, one of them at least. */
  there: LinkLine | undefined;
  back: LinkLine | undefined;
}

/** Whether a door goes each way. Ticking a way no link has writes it, with
 * the other way's rule. */
export function DoorSides({ door, rooms, there, back }: DoorSidesProps) {
  const write = useWrite();

  const names = door.sides?.map((s) => partLabel(rooms, s.room, s.part)) ?? [];
  const ways = [
    { link: there, other: back, name: `From ${names[0]} to ${names[1]}` },
    { link: back, other: there, name: `From ${names[1]} to ${names[0]}` },
  ];

  return (
    <div className="mt-1.5 flex flex-wrap gap-x-4 gap-y-1 text-xs">
      {ways.map(({ link, other, name }) => (
        // biome-ignore lint/a11y/noLabelWithoutControl: the checkbox inside is its control
        <label key={name} className="flex items-center gap-1.5">
          <Checkbox
            checked={link !== undefined && !link.off}
            aria-label={name}
            onCheckedChange={(on) =>
              write(async () => {
                if (link)
                  await call(
                    commands.devChangeLink(
                      atOf(link),
                      { off: on !== true },
                      "alone",
                    ),
                  );
                else if (other)
                  await call(commands.devSetBoth(atOf(other), true));
              })
            }
          />
          {name}
        </label>
      ))}
    </div>
  );
}
