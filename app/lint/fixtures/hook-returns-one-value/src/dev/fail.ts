// Three derives from different subscriptions, behind one call.
export function usePlaces() {
  const places = useDev((s) => s.options.places);
  const starred = useUi((s) => s.dev.starred);
  const recent = useUi((s) => s.dev.recent.places);
  const query = useUi((s) => s.dev.teleport.places);
  const shown = areas(places, query);
  const stars = spots(starred, query);
  const lately = spots(recent, query);

  return { stars, lately, shown }; // expect-error
}

// Memoized, it's the same bundle.
export function useLists() {
  const read = useDev((s) => s.live.read);
  const stars = useUi((s) => s.dev.stars.actors);

  return useMemo(() => ({ rows: read.list, starred: stars }), [read, stars]); // expect-error
}

// As a tuple, and as an arrow.
export const usePair = () => {
  const map = useDev((s) => s.game.state?.map);
  const tab = useUi((s) => s.dev.tab);

  return [map, tab] as const; // expect-error
};

// Through another hook's result.
export function useBoth() {
  const actors = useActors();
  const sort = useUi((s) => s.dev.sort.warp);

  return { actors, sort }; // expect-error
}
