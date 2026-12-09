const isObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

/** What a saved view keeps of pages that are gone: Play's History filter
 * and Get Started card, a Play folder that isn't one now (History, the
 * Archipelago folder), and the Test Setup page, whose route opens
 * Settings. */
export function dropGone(
  saved: Record<string, unknown>,
): Record<string, unknown> {
  const { getStarted: _, play, route, ...rest } = saved;
  const out: Record<string, unknown> = { ...rest };
  if (isObject(route))
    out.route =
      route.section === "test" ? { ...route, section: "settings" } : route;
  if (isObject(play)) {
    const { history: _history, tab, ...kept } = play;
    out.play = {
      ...kept,
      tab: tab === "standard" || tab === "favorites" ? tab : null,
    };
  }
  return out;
}
