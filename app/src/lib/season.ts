import type { SeasonPick } from "@/bindings";
import type { Change } from "@/lib/saved-sets";

/** The season's name among the palettes: its lock's and its drift's key. */
export const SEASON = "season";

/** The seasons the world can be in, as the Colors page offers them. */
export const SEASONS: { id: SeasonPick; label: string }[] = [
  { id: "vanilla", label: "Vanilla" },
  { id: "winter", label: "Winter" },
  { id: "random", label: "Random" },
];

/** What Random draws from. */
const DRAWN = SEASONS.map((s) => s.id).filter((id) => id !== "random");

/** A season in words. */
export const seasonWords = (pick: SeasonPick | undefined) =>
  SEASONS.find((s) => s.id === (pick ?? "vanilla"))?.label ?? "";

/** A season drawn now, as a seed would draw it. */
export const drawSeason = (): SeasonPick =>
  DRAWN[Math.floor(Math.random() * DRAWN.length)] ?? "vanilla";

/** Sets the season to `pick`, unless it's locked. */
export const randomizeSeason =
  (pick: SeasonPick): Change =>
  (c) =>
    c.color_locks.includes(SEASON) ? {} : { season: pick };
