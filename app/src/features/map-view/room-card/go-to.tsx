/** Props for {@link GoTo}. */
interface GoToProps {
  children: React.ReactNode;
  onOpen: () => void;
}

/** What a card names, which a click opens. */
export function GoTo({ children, onOpen }: GoToProps) {
  return (
    <button
      type="button"
      className="text-left text-xs hover:underline"
      onClick={onOpen}
    >
      {children}
    </button>
  );
}
