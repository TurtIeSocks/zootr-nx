import { useEffect } from "react";
import type { DevRooms } from "@/bindings";
import { InlineError } from "@/components/callout";
import type { DevPick } from "@/features/map-view/dev-picks";
import { dropWithCard } from "@/features/map-view/outline-draft";
import { numberOf } from "@/features/map-view/part-title";
import { CardHead } from "@/features/map-view/room-card/card-head";
import { DoorCard } from "@/features/map-view/room-card/door-card";
import { GuessesCard } from "@/features/map-view/room-card/guesses-card";
import { PartCard } from "@/features/map-view/room-card/part-card";
import { SignCard } from "@/features/map-view/room-card/sign-card";
import { SwitchCard } from "@/features/map-view/room-card/switch-card";
import { partOf, useRooms } from "@/features/map-view/rooms-data";
import { RequestProvider } from "@/lib/request-provider";

/** Props for {@link RoomCard}. */
interface RoomCardProps {
  pick: DevPick;
  onClose: () => void;
}

/** The dev mode card docked beside the map (draw the logic spec, 2), of a
 * room, an area or a zone, a door between two, a switch in one, a warning
 * sign, or the map's guesses. Its
 * writes' failures show in it, as does a map's logic that can't be read.
 * An outline being drawn and the floor zones picked go with a room's. */
export function RoomCard({ pick, onClose }: RoomCardProps) {
  const rooms = useRooms(pick.map);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a door's card shows no outline to save
  useEffect(() => dropWithCard, [pick.kind]);

  return (
    <section
      aria-label="Room detail"
      className="min-h-0 w-[28rem] max-w-[60%] shrink-0 overflow-auto border-line border-l p-3 text-[13px]"
    >
      <RequestProvider inline>
        {rooms.status === "ok" ? (
          <CardOf pick={pick} data={rooms.data} onClose={onClose} />
        ) : (
          <>
            <CardHead heading={headingOf(pick)} onClose={onClose} />
            <InlineError
              error={rooms.status === "error" ? rooms.error : undefined}
            />
          </>
        )}
      </RequestProvider>
    </section>
  );
}

/** What a card is titled before its map's rooms are read. */
function headingOf(pick: DevPick) {
  const at = partOf(pick);
  if (at) return numberOf(at);
  if (pick.kind === "guesses") return "Guesses to review";
  if (pick.kind === "sign") return "Not mapped";
  return pick.kind === "door" ? "Door" : "Switch";
}

/** Props for {@link CardOf}. */
interface CardOfProps extends RoomCardProps {
  data: DevRooms;
}

/** The card of what's picked, once its map's rooms are read. */
function CardOf({ pick, ...card }: CardOfProps) {
  const at = partOf(pick);

  if (at) return <PartCard at={at} {...card} />;

  if (pick.kind === "guesses") return <GuessesCard map={pick.map} {...card} />;

  if (pick.kind === "door")
    return <DoorCard key={pick.id} map={pick.map} id={pick.id} {...card} />;

  if (pick.kind === "sign")
    return <SignCard key={pick.id} map={pick.map} id={pick.id} {...card} />;

  return (
    <SwitchCard key={pick.id} map={pick.map} hash={Number(pick.id)} {...card} />
  );
}
