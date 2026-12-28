import { Check, Trash2 } from "lucide-react";
import { useEffect, useRef } from "react";
import { commands, type DevRoom } from "@/bindings";
import { NO_GUESS } from "@/features/map-view/dev-picks";
import {
  type GuessedLink,
  guessShown,
  showGuess,
  shows,
} from "@/features/map-view/guesses";
import { atOf } from "@/features/map-view/links";
import { LinkNeeds } from "@/features/map-view/room-card/link-needs";
import { WriteButton } from "@/features/map-view/room-card/write-button";
import { viaColor } from "@/features/map-view/rooms";
import { partLabel } from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";
import { cn } from "@/lib/utils";
import { useChecks } from "@/stores/checks";

/** Props for {@link GuessRow}. */
interface GuessRowProps {
  map: string;
  rooms: DevRoom[];
  guess: GuessedLink;
  /** The guess to show once this one is done with, if there's another. */
  next: string | undefined;
}

/** A link to review: its two ends, its way and its rule, with a button to
 * approve it and one to delete it. A click shows it on the map and opens
 * its rule to change. */
export function GuessRow({ map, rooms, guess, next }: GuessRowProps) {
  const picked = useChecks((s) =>
    shows(guess, guessShown(s.picked, map) ?? NO_GUESS),
  );

  const row = useRef<HTMLLIElement>(null);

  const { link, back, room, key } = guess;
  const from = partLabel(rooms, link.from_room, link.from);
  const to = partLabel(rooms, link.to, link.to_part);
  const name = `${from} ${back ? "↔" : "→"} ${to}`;
  const what = `link from ${from} to ${to} by ${link.via}`;

  /** Runs `write`, then shows the next while this is the one shown. */
  const done = async (write: () => Promise<unknown>) => {
    await write();
    if (picked) showGuess(map, next);
  };
  const approve = async () => {
    for (const l of back ? [link, back] : [link])
      if (l.line.guess)
        await call(commands.devReview({ kind: "link", at: atOf(l) }));
  };

  // Picked on the map, it may be out of view.
  useEffect(() => {
    if (picked) row.current?.scrollIntoView({ block: "nearest" });
  }, [picked]);

  return (
    <li
      ref={row}
      className={cn(
        "-mx-1 rounded px-1 py-0.5",
        picked ? "bg-surface-sunken" : "hover:bg-hover",
        link.off && "opacity-60",
      )}
    >
      <div className="flex items-center gap-1 text-xs">
        <button
          type="button"
          aria-pressed={picked}
          className="min-w-0 flex-1 text-left"
          onClick={() => showGuess(map, picked ? NO_GUESS : key)}
        >
          <span className="block truncate">{name}</span>
          <span className="flex items-center gap-1 text-[11px] text-ink-faint">
            <span
              aria-hidden
              className="size-2 shrink-0 rounded-full"
              style={{ background: viaColor(link.via) }}
            />
            {link.via}
            <code className="truncate">{link.line.needs}</code>
          </span>
        </button>
        <WriteButton
          icon
          aria-label={`Approve the ${what}`}
          write={() => done(approve)}
        >
          <Check />
        </WriteButton>
        <WriteButton
          icon
          aria-label={`Delete the ${what}`}
          write={() => done(() => call(commands.devDeleteLink(atOf(link))))}
        >
          <Trash2 />
        </WriteButton>
      </div>
      {picked && (
        <LinkNeeds
          map={map}
          rooms={rooms}
          place={room.place}
          link={link}
          what={what}
          back="paired"
        />
      )}
    </li>
  );
}
