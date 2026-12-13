// Every draw is `read`, `query` or `sort` changing.
function LiveRows() {
  const read = useDev((s) => s.live.read);
  const query = useDev((s) => s.live.query);
  const sort = useUi((s) => s.dev.sort.nearby);
  const rows = useMemo(() => rowsOf(read, query, sort), [read, query, sort]); // expect-error

  return <ul>{rows.map(row)}</ul>;
}

// Through a value made from the subscription too.
function Hidden() {
  const hidden = useDev((s) => s.live.hidden);
  const count = hidden.length;
  const chips = useMemo(() => hidden.slice(0, count), [hidden, count]); // expect-error

  return <ul>{chips.map(chip)}</ul>;
}

// An effect doesn't draw it.
function Reads() {
  const map = useDev((s) => s.game.state?.map);
  const label = useMemo(() => area(map), [map]); // expect-error
  useEffect(() => void read(map), [map]);

  return <span>{label}</span>;
}
