// `can` draws it too, and the hits needn't be found again then.
function Palette() {
  const places = useDev((s) => s.options.places);
  const can = useDev((s) => s.ready);
  const hits = useMemo(() => top(places), [places]);

  return <List hits={hits} muted={!can} />;
}

// Its state draws it.
function Search() {
  const [query, setQuery] = useState("");
  const names = useDev((s) => s.options.names);
  const found = useMemo(() => names.filter(holds), [names]);

  return <Field value={query} onChange={setQuery} found={found} />;
}

// Its caller's draws are its own.
export function useGoals(name: string) {
  const lines = useDev((s) => s.tests.setups[name]?.goals);

  return useMemo(() => lines?.map(unread), [lines]);
}

// A hook draws with its caller, whose state and props can't be seen here.
export function useLiveRows() {
  const read = useDev((s) => s.live.read);
  const query = useDev((s) => s.live.query);

  return useMemo(() => rowsOf(read, query), [read, query]);
}

function Row({ id }: { id: string }) {
  const row = useDev((s) => s.rows[id]);
  const text = useMemo(() => words(row), [row]);

  return <li>{text}</li>;
}

// Another hook's draws can't be seen from here.
function Near() {
  const at = useLinkPos();
  const actors = useDev((s) => s.placed);
  const near = useMemo(() => nearest(actors), [actors]);

  return <span>{distance(at, near)}</span>;
}

// Its identity is compared, and it says by what.
function Chart() {
  const points = useDev((s) => s.points);
  // biome-ignore lint/plugin/memoEarnsItsPlace: Plot is a memo component
  const line = useMemo(() => fit(points), [points]);

  return <Plot line={line} />;
}

// No subscription at all.
function Fixed() {
  const table = useMemo(() => build(), []);

  return <Table rows={table} />;
}
