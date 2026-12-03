import type { GameClock } from "@/bindings";

/** Whether it's day, by the game's own pair: the Sun's Song's flow writes
 * 6:00 for day and 20:00 for night. Nothing in the data states one day
 * boundary for everything, so this is the pair the game commits to. */
export const isDay = (hour: number): boolean => hour >= 6 && hour < 20;

/** "14:32". */
export const hhmm = (clock: GameClock): string =>
  `${String(clock.hour).padStart(2, "0")}:${String(clock.minute).padStart(2, "0")}`;
