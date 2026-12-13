// One derive from all it reads.
export function useShown() {
  const places = useDev((s) => s.options.places);
  const query = useUi((s) => s.dev.teleport.places);

  return areas(places, query);
}

// A value and what changes it.
export function useStar(kind: Kind, name: string) {
  const on = useUi((s) => s.dev.stars[kind].includes(name));
  const toggle = () => useUi.setPath(`dev.stars.${kind}`, toggled(name));

  return { on, toggle };
}

// A setter written where it's given back.
export function useQuery() {
  const query = useUi((s) => s.dev.teleport.places);

  return [query, (next: string) => useUi.setPath("dev.teleport.places", next)];
}

// One read with a fixed word beside it.
export function useRows(): View {
  const read = useDev((s) => s.live.read);
  const query = useDev((s) => s.live.query);

  if (read.status !== "ok") return read;
  return { status: "ok", rows: read.list.filter((n) => matches(n, query)) };
}

// Two faces of the same subscriptions change together.
export function useEnds() {
  const list = useDev((s) => s.live.hidden);

  return { first: list[0], last: list.at(-1) };
}

// Local state isn't a subscription.
export function useToggle() {
  const [on, setOn] = useState(false);
  const [count, setCount] = useState(0);

  return { on, count, setOn, setCount };
}

// Not a hook.
export function both() {
  return { a: useDev.getState().ready, b: useUi.getState().dev.tab };
}
