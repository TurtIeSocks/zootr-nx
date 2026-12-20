import { useRequestError } from "@/lib/request";

/** Why the card's last write failed, where the eye already is. */
export function CardError() {
  const error = useRequestError();

  if (!error) return null;

  return (
    <p
      role="alert"
      className="mt-1 rounded bg-danger-soft px-1.5 py-1 text-danger-ink text-xs"
    >
      {error}
    </p>
  );
}
