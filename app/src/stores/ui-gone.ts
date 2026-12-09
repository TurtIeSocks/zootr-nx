const isObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

/** What a saved view keeps of pages that are gone: nothing of Play's old
 * folders (History, Archipelago, Build, Favorites), its New seed box or its
 * Get Started card, and the Test Setup page's route opens Settings. */
export function dropGone(
  saved: Record<string, unknown>,
): Record<string, unknown> {
  const { getStarted: _, play: _play, newSeed: _seed, route, ...rest } = saved;
  const out: Record<string, unknown> = { ...rest };
  if (isObject(route))
    out.route =
      route.section === "test" ? { ...route, section: "settings" } : route;
  return out;
}
