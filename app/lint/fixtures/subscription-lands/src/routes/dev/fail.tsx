// The tab feeds a picker and a branch two elements in: each wants its own
// component.
function ActorsTab() {
  const [tab, setTab] = useUi.usePath("dev.actors.tab"); // expect-error
  return (
    <div>
      <Segmented value={tab} onValueChange={setTab} />
      <MapGate>{tab === "nearby" ? <Nearby /> : <MapActors />}</MapGate>
    </div>
  );
}

// Every tab redraws when one opens.
function Tabs() {
  const open = useUi((s) => s.dev.tab); // expect-error
  return (
    <div role="tablist">
      {TABS.map((t) => (
        <Tab key={t.id} {...t} selected={t.id === open} />
      ))}
    </div>
  );
}

// `can` belongs to the button, `count` to nobody: only the click reads it.
function GiveRow() {
  const can = useCanSend(); // expect-error
  const count = useUi((s) => s.dev.give.count); // expect-error
  return (
    <div>
      <span>Give</span>
      <Button disabled={!can} />
      <Button onClick={() => void give("x", count)} />
    </div>
  );
}

// A handler kept in a const is still a handler.
const Sender = () => {
  const item = useUi((s) => s.dev.give.item); // expect-error
  const send = () => void give(item, 1);
  return <Button onClick={send}>Give</Button>;
};

// A fragment with several children has no single root.
function GiveSelect() {
  const items = useDev((s) => s.options.items); // expect-error
  const stars = useStars("items"); // expect-error
  return (
    <>
      <NameField names={items} first={stars.list} />
      <FieldStar names={items} />
    </>
  );
}

// A derive carries what it read to where it lands.
function Places() {
  const places = useDev((s) => s.options.places); // expect-error
  const shown = useMemo(() => areas(places), [places]);
  return (
    <>
      <SearchInput />
      <div>
        {shown.map((a) => (
          <PlaceGroup key={a.area} title={a.area} />
        ))}
      </div>
    </>
  );
}

// Local state is held to the same: `editing` only picks one child of the
// row, so the row's icon redraws with it.
function Line({ id }: { id: string }) {
  const [editing, setEditing] = useState(false); // expect-error
  return (
    <div>
      <Icon id={id} />
      {editing ? (
        <NameField id={id} onDone={() => setEditing(false)} />
      ) : (
        <NameButton id={id} onEdit={() => setEditing(true)} />
      )}
    </div>
  );
}

// A store value that picks one child among several is that child's.
function Actions({ id }: { id: string }) {
  const state = useLive((s) => s.status.state); // expect-error
  return (
    <span>
      <CopyButton id={id} />
      {state === "recording" && <MuteButton id={id} />}
    </span>
  );
}

// A draft only its field reads.
function Rename() {
  const [name, setName] = useState(""); // expect-error
  return (
    <form>
      <Label>Name</Label>
      <Input value={name} onChange={setName} />
    </form>
  );
}

// Written and read inside one child, through a handler made from the
// setter: that child is its home.
function Notes({ id }: { id: string }) {
  const [shown, setShown] = useState(false); // expect-error
  const flip = () => setShown((s) => !s);
  return (
    <div>
      <Icon id={id} />
      <footer>
        <button type="button" onClick={flip}>
          Notes
        </button>
        {shown && <NoteList id={id} />}
      </footer>
    </div>
  );
}

// A setter in an effect marks nothing: the state moves with its effect.
function Clock() {
  const [now, setNow] = useState(0); // expect-error
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, []);
  return (
    <div>
      <Icon id="clock" />
      <time>{now}</time>
    </div>
  );
}
