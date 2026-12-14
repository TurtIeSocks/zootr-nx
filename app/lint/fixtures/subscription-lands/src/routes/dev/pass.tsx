// Both subscriptions feed the root element's own props.
function HistoryButton() {
  const empty = useDev((s) => s.activity.log.length === 0);
  const [open, setOpen] = useDev.usePath("activity.open");
  return (
    <GhostIconButton
      aria-expanded={open}
      disabled={empty}
      onClick={() => setOpen(!open)}
    >
      <ChevronUp className={cn(open && "rotate-180")} />
    </GhostIconButton>
  );
}

// A root's only child is root too.
function WarpButton({ name }: { name: string }) {
  const can = useCanSend();
  return (
    <Tip tip="Warp beside">
      <button type="button" disabled={!can}>
        {name}
      </button>
    </Tip>
  );
}

// The value decides what is returned.
function Palette() {
  const open = useDev((s) => s.palette);
  if (!open) return null;
  return <PaletteDialog />;
}

// A derive passes through what it read, and an expression straight inside
// the root is the root's.
function Body() {
  const tab = useUi((s) => s.dev.tab);
  const stopped = useDev((s) => !s.game.state && !s.browsing);
  const id = useMemo(() => tabId(tab), [tab]);
  return (
    <div role="tabpanel" aria-labelledby={id}>
      {stopped ? <NotRunning /> : BODIES[tab]}
    </div>
  );
}

// An effect and another hook's argument are the component's own business.
function LiveReads() {
  const map = useDev((s) => s.game.state?.map);
  const sort = useUi((s) => s.dev.sort.nearby);
  const link = useLinkPos(sort === "near");
  useEffect(() => {
    if (map) void readLive();
  }, [map]);
  return <p>{link}</p>;
}

// Local state the root element reads is the component's own, and a custom
// hook's action used in a handler is fine.
function Counter() {
  const [n, setN] = useState(0);
  const star = useStar("actors", "a");
  return (
    <button
      type="button"
      aria-pressed={star.on}
      data-count={n}
      onClick={star.toggle}
    >
      <b onClick={() => setN(n + 1)} />
    </button>
  );
}

// Local state that picks the root is the component's own branching.
function NameCell({ id }: { id: string }) {
  const [editing, setEditing] = useState(false);
  return editing ? (
    <NameField id={id} onDone={() => setEditing(false)} />
  ) : (
    <NameButton id={id} onEdit={() => setEditing(true)} />
  );
}

// A branch that is the root's only child is the root's branching too.
function Gate() {
  const open = useUi((s) => s.dev.open);
  return <Frame>{open && <Panel />}</Frame>;
}

// A value beside its siblings, with no element picked, is the root's text.
function Count() {
  const n = useUi((s) => s.dev.count);
  return (
    <p>
      <Icon />
      {n > 9 ? "many" : n}
    </p>
  );
}

// Each branch of the return is a root.
const Mark = memo(function Mark() {
  const on = useUi((s) => s.on);
  return on ? <Star className={cn(on && "gold")} /> : <Circle />;
});

// Local state one child writes and another reads meets here: the toggle
// writes `open`, the details beside it read it.
function Details({ text }: { text: string }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen((o) => !o)}>
        Details
      </button>
      {open && <p>{text}</p>}
    </>
  );
}

// The same through a handler made from the setter: the button opens the
// dialog, the dialog closes itself.
function RestoreButton() {
  const [asking, setAsking] = useState(false);
  const ask = () => setAsking(true);
  return (
    <div>
      <Button onClick={ask}>Restore</Button>
      <ConfirmDialog open={asking} onClose={() => setAsking(false)} />
    </div>
  );
}

// A search box writes the query and a list beside it reads it.
function Search() {
  const [query, setQuery] = useState("");
  return (
    <section>
      <Input value={query} onChange={setQuery} />
      <Results query={query} />
    </section>
  );
}

// Local state the root's own handler reads is the root's: a handler can't
// read it with getState().
function NameForm({ onSave }: { onSave: (name: string) => void }) {
  const [name, setName] = useState("");
  return (
    <form onSubmit={() => onSave(name)}>
      <Label>Name</Label>
      <div>
        <Input value={name} onChange={setName} />
      </div>
    </form>
  );
}
