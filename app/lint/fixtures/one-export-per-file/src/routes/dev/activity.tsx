function EntryIcon() { // expect-error
  return <i />;
}

export function Activity() {
  return <EntryIcon />;
}

export const Ago = () => <span />; // expect-error
