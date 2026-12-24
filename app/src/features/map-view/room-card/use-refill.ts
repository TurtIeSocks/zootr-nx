import { useState } from "react";

/** Fills a field again when `value`, what it says on disk, changes: only
 * where nobody typed over it, or its `text` was saved. What's being typed
 * stays. Gives back what to call once its text is saved. */
export function useRefill(
  value: string,
  text: string,
  setText: (text: string) => void,
) {
  const [from, setFrom] = useState(value);
  const [saved, setSaved] = useState<string | null>(null);

  if (from !== value) {
    setFrom(value);
    setSaved(null);
    if (text.trim() === from.trim() || text === saved) setText(value);
  }

  return () => setSaved(text);
}
