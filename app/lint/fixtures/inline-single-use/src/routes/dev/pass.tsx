export function Nearby() {
  return (
    <>
      <HiddenCard />
      <Note />
      <Note />
      <ul>
        {ROWS.map((r) => (
          <Row key={r} />
        ))}
      </ul>
      <Field icon={Mark} />
      <Kept />
    </>
  );
}

// It subscribes.
function HiddenCard() {
  const chips = useHiddenChips();
  return <div>{chips.length}</div>;
}

// Used twice.
function Note() {
  return <p />;
}

// A list's row.
function Row() {
  return <li />;
}

// Used as a value.
function Mark() {
  return <i />;
}

// Memoized on purpose.
const Kept = memo(function Kept() {
  return <b />;
});

// Its parent subscribes, so the split keeps this out of the parent's redraw.
function Parent() {
  const on = useUi((s) => s.on);
  return <div aria-pressed={on}><Static /></div>;
}

function Static() {
  return <span />;
}
