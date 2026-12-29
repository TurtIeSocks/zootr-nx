import type { DevRooms } from "@/bindings";
import { openPick } from "@/features/map-view/dev-picks";
import { countOf, guessesOf } from "@/features/map-view/guesses";
import { CardError } from "@/features/map-view/room-card/card-error";
import { CardHead } from "@/features/map-view/room-card/card-head";
import { CheckRow } from "@/features/map-view/room-card/check-row";
import { GoTo } from "@/features/map-view/room-card/go-to";
import { GuessRow } from "@/features/map-view/room-card/guesses-card/guess-row";
import { SwitchRule } from "@/features/map-view/room-card/switch-rule";
import { zonesOf } from "@/features/map-view/room-card/zones-of";

/** Props for {@link GuessesCard}. */
interface GuessesCardProps {
  map: string;
  data: DevRooms;
  onClose: () => void;
}

/** Everything on a map that isn't reviewed yet, to approve, change or drop
 * one after another: its links, each shown on the map by a click, then its
 * checks' and its switches' rules. */
export function GuessesCard({ map, data, onClose }: GuessesCardProps) {
  const { rooms } = data;
  const guesses = guessesOf(data);
  const { links, checks, switches } = guesses;
  const keys = links.map((l) => l.key);

  return (
    <>
      <CardHead
        heading="Guesses to review"
        unreviewed={countOf(guesses)}
        onClose={onClose}
      />
      <CardError />
      {countOf(guesses) === 0 && (
        <p className="mt-2 text-ink-muted text-xs">
          Nothing left to review on this map
        </p>
      )}
      <ul aria-label="Guesses" className="mt-2">
        {links.map((guess, i) => (
          <GuessRow
            key={guess.key}
            map={map}
            rooms={rooms}
            guess={guess}
            next={keys[i + 1] ?? keys[i - 1]}
          />
        ))}
        {checks.map(({ room, entry }) => (
          <CheckRow
            key={`check:${room.leaf}:${room.part}:${entry.hash}`}
            rule={entry}
            room={room}
            zones={zonesOf(rooms, room)}
          />
        ))}
        {switches.map(({ room, entry }) => (
          <SwitchRule
            key={`switch:${room.leaf}:${entry.hash}`}
            sw={entry}
            room={room}
            rooms={rooms}
          >
            <GoTo
              onOpen={() =>
                openPick({ kind: "switch", map, id: `${entry.hash}` })
              }
            >
              {entry.name}
            </GoTo>
          </SwitchRule>
        ))}
      </ul>
    </>
  );
}
