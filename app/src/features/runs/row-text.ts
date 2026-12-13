import { ago } from "@/lib/format";

/** A day in words: "today", else the date ("Dec 5"). */
export function onDay(seconds: number, now = new Date()): string {
  const at = new Date(seconds * 1000);
  if (at.toDateString() === now.toDateString()) return "today";
  return at.toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

/** Time played, from seconds: "3 h 12 m", "12 m". */
export function playedFor(seconds: number): string {
  const minutes = Math.floor(seconds / 60);
  const hours = Math.floor(minutes / 60);
  return hours > 0 ? `${hours} h ${minutes % 60} m` : `${minutes} m`;
}

/** When a run was last played: how long ago, within a day, else the date. */
export function lastPlayed(seconds: number, now = Date.now()): string {
  return now - seconds * 1000 < 86_400_000 * 7
    ? ago(seconds * 1000, now)
    : onDay(seconds, new Date(now));
}

/** "214 of 1,709". */
export const outOf = (found: number, total: number) =>
  `${found.toLocaleString("en-US")} of ${total.toLocaleString("en-US")}`;
