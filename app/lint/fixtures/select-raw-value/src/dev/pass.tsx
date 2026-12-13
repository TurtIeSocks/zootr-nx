function LastEntry() {
  const last = useDev((s) => s.activity.log.at(0));
  if (!last) return null;
  return <EntryIcon entry={last} />;
}

function Clock() {
  const clock = useDev((s) => s.clock);
  return <span>{hhmm(clock)}</span>;
}

// A method call and `.length` read the whole list.
function RecentGives() {
  const gives = useUi((s) => s.dev.recent.gives);
  const [names] = useDev.usePath("options.names");
  if (gives.length === 0) return null;
  return <ul>{gives.map((g) => names.includes(g.item) && <li key={g.item} />)}</ul>;
}

// A custom hook's result is its own business.
function FieldStar() {
  const stars = useStars("items");
  return <StarButton on={stars.list.includes("a")} onToggle={stars.toggle} />;
}

// Passed whole to a component of this file that uses it whole.
function Row() {
  const actor = useDev((s) => s.live.actor);
  return <Name actor={actor} />;
}

function Name({ actor }: { actor: Actor }) {
  return <span>{label(actor)}</span>;
}

// A list walked by index is read whole.
function useGoals(name: string) {
  const read = useDev((s) => s.tests.goals[name]) ?? NONE;
  return LINES.map((l, i) => read[i] ?? unread(l));
}
