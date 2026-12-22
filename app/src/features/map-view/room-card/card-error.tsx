import { useRequestError } from "@/lib/request";

/** Why the card's last write failed, held at the top of a card scrolled
 * down to the row that was saved. */
export function CardError() {
  const error = useRequestError();

  if (!error) return null;

  return (
    <p
      role="alert"
      className="sticky top-0 z-10 mt-1 rounded bg-danger-soft px-1.5 py-1 text-danger-ink text-xs"
    >
      {error}
    </p>
  );
}
