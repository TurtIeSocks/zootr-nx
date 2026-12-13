// Two fields read, the whole warp subscribed to.
function WarpSpot() {
  const warp = useDev((s) => s.lastWarp); // expect-error
  return (
    <span>
      {warp?.map} {warp.spot}
    </span>
  );
}

function Follow() {
  const { follow, query } = useDev((s) => s.live); // expect-error
  return <span>{follow ? query : ""}</span>;
}

function Sorted() {
  const [sort] = useUi.usePath("dev.sort"); // expect-error
  return <span>{sort.nearby}</span>;
}

// In a hook too.
function useHits() {
  const [options] = useDev.usePath("options"); // expect-error
  return useMemo(() => top(options.items, options.names), [options]);
}

// One step into a component of this file that only reads fields.
function Row() {
  const actor = useDev((s) => s.live.actor); // expect-error
  return <Name actor={actor} />;
}

function Name({ actor }: { actor: Actor }) {
  return <span>{actor.name}</span>;
}

function Other() {
  const row = useDev((s) => s.live.row); // expect-error
  return <Near row={row} />;
}

function Near({ row: { near } }: { row: Row }) {
  return <span>{near}</span>;
}

function First() {
  const log = useDev((s) => s.activity.log); // expect-error
  return <span>{log[0]}</span>;
}
