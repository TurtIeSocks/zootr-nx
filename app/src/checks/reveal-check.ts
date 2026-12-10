import { reveal, rowId } from "@/shell/find/reveal";

/** Scrolls the open checks list to a check: false when it doesn't show. */
type Scroller = (hash: string) => boolean;

/** The open list's scroller, while one is open. */
let scroller: Scroller | null = null;
/** A check asked for before a list could show it. */
let wanted: string | null = null;

/** Brings check `hash` into the checks list, which draws only the rows in
 * view, then reveals it. The page may not be open yet: the list scrolls to
 * it once it is. */
export function revealCheck(hash: string) {
  if (!scroller?.(hash)) wanted = hash;
  reveal(rowId.check(hash));
}

/** Sets the open list's scroller, and scrolls to a check asked for before
 * it opened. Returns what takes it away. */
export function listScrolls(scroll: Scroller): () => void {
  scroller = scroll;
  if (wanted && scroll(wanted)) wanted = null;
  return () => {
    if (scroller === scroll) scroller = null;
  };
}
