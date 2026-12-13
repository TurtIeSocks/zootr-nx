function Tabs() {
  const [open] = useUi.usePath("dev.tab"); // expect-error
  return <span>{open}</span>;
}

// The setter is bound and never called.
function Unused() {
  const [query, setQuery] = useUi.usePath(`dev.teleport.actors`); // expect-error
  return <span>{query}</span>;
}

function Reset() {
  const [, setQuery] = useUi.usePath("dev.teleport.actors"); // expect-error
  return <button type="button" onClick={() => setQuery("")} />;
}

// In a hook too.
function useLiveReads() {
  const [map] = useDev.usePath("game.state.map"); // expect-error
  useEffect(() => void map, [map]);
}
