import { ListChecks } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { closeCard } from "@/features/map-view/dev-picks";
import {
  countOf,
  guessesOf,
  guessShown,
  openGuesses,
} from "@/features/map-view/guesses";
import { useLevelMap, useRooms } from "@/features/map-view/rooms-data";
import { useChecks } from "@/stores/checks";

/** Lists what isn't reviewed yet on the map shown, with how many there are,
 * lit while the list is open. */
export function ReviewButton() {
  const map = useLevelMap();

  const on = useChecks((s) => guessShown(s.picked, map) !== null);

  const rooms = useRooms(map);

  if (!map) return null;

  const left = rooms.status === "ok" ? countOf(guessesOf(rooms.data)) : 0;

  return (
    <TipButton
      label="Review guesses"
      pressed={on}
      variant={on ? "selected" : "secondary"}
      className="relative shadow-md"
      disabled={left === 0 && !on}
      tip={
        left
          ? `${left} ${left === 1 ? "guess" : "guesses"} on this map to review`
          : "No guesses on this map to review"
      }
      onClick={() => (on ? closeCard() : openGuesses(map))}
    >
      <ListChecks />
      {left > 0 && (
        <span className="-top-1.5 -right-1.5 absolute rounded-full bg-gold-soft px-1 text-[10px] text-gold-ink tabular-nums leading-4">
          {left}
        </span>
      )}
    </TipButton>
  );
}
