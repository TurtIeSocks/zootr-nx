import { useEffect, useEffectEvent } from "react";
import { NO_GUESS } from "@/features/map-view/dev-picks";
import { guessesOf, guessShown, shows } from "@/features/map-view/guesses";
import { isPart, useLevelMap, useRooms } from "@/features/map-view/rooms-data";
import type { Level, Point } from "@/lib/map/levels";
import { useChecks } from "@/stores/checks";

/** Props for {@link GuessInView}. */
interface GuessInViewProps {
  level: Level;
  onLevel: (level: Level) => void;
  /** Moves the map over to a point, and in to `wide` m. */
  bring: (at: Point, wide: number) => void;
}

/** How much of the map shows round a link's arrow: this many times its
 * length, and no less than this, in m. */
const ROUND = 4;
const LEAST = 50;

/** Moves the map in to the guess shown, its floor first, when another is.
 * Draws nothing. */
export function GuessInView({ level, onLevel, bring }: GuessInViewProps) {
  const map = useLevelMap();

  const shown = useChecks((s) => guessShown(s.picked, map));

  const rooms = useRooms(map);

  const go = useEffectEvent((id: string) => {
    if (rooms.status !== "ok") return;
    const found = guessesOf(rooms.data).links.find((g) => shows(g, id));
    if (!found) return;
    const { link, room } = found;
    if (room.floor && level.floor && room.floor !== level.floor)
      onLevel({ ...level, floor: room.floor });
    const into = { room: link.to, part: link.to_part };
    const there = rooms.data.rooms.find((r) => isPart(r, into));
    const ends = link.ends ?? [room.label, there?.label ?? room.label];
    const [a, b] = ends;
    if (!a || !b) return;
    const half = (i: 0 | 1) => ((a[i] ?? 0) + (b[i] ?? 0)) / 2;
    const long = Math.hypot(
      (a[0] ?? 0) - (b[0] ?? 0),
      (a[1] ?? 0) - (b[1] ?? 0),
    );
    bring(
      [half(0), room.height ?? there?.height ?? 0, half(1)],
      Math.max(long * ROUND, LEAST),
    );
  });

  const ready = rooms.status === "ok";

  useEffect(() => {
    if (ready && shown && shown !== NO_GUESS) go(shown);
  }, [ready, shown]);

  return null;
}
