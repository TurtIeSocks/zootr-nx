import type { Listing, Overlay } from "@/bindings";

/** A mod's name: its folder's, the one above `romfs` when picked there. */
export function modName(path: string): string {
  const parts = path.split(/[\\/]+/).filter(Boolean);
  const last = parts.pop() ?? path;
  return last === "romfs" ? (parts.pop() ?? last) : last;
}

/** What a mod shares with the mods above it. */
export interface Overlap {
  /** How many of its files an on mod above it also has. */
  count: number;
  /** The highest on mod among them, which wins. */
  winner: string;
}

/** For each mod, the files it shares with the on mods above it, or null
 * for none. An off mod, or one not listed yet, shares nothing. */
export function overlaps(
  mods: Overlay[],
  listings: Record<string, Listing | null | undefined>,
): (Overlap | null)[] {
  return mods.map((mod, i) => {
    const mine = listings[mod.path]?.files;
    if (!mod.on || !mine) return null;
    const above = mods
      .slice(0, i)
      .filter((m) => m.on)
      .map((m) => ({ path: m.path, files: new Set(listings[m.path]?.files) }));
    const shared = mine.filter((f) => above.some((a) => a.files.has(f)));
    if (shared.length === 0) return null;
    const winner = above.find((a) => shared.some((f) => a.files.has(f)));
    return { count: shared.length, winner: modName(winner?.path ?? "") };
  });
}
