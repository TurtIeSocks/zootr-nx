import { useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";

/** The mark with `data-pin` `hash` within `box`, for a card to sit beside,
 * or null with none. It looks again whenever marks come or go under `box`
 * (a level change takes its pins away) or one's `data-pin` changes (a
 * twin takes over a done check's pin), not when they only move, so the
 * caller needn't draw for that. */
export function useAnchor(
  box: React.RefObject<HTMLElement | null>,
  hash: string | null,
) {
  const [anchor, setAnchor] = useState<Element | null>(null);

  const shown = useRef<Element | null>(null);

  useLayoutEffect(() => {
    const root = box.current;
    const find = (sync: boolean) => {
      const next = hash
        ? (root?.querySelector(`[data-pin="${hash}"]`) ?? null)
        : null;
      if (next === shown.current) return;
      shown.current = next;
      // The observer reports from a microtask, outside React's render:
      // the card moves before paint, not a frame on a mark that's gone.
      if (sync) flushSync(() => setAnchor(next));
      else setAnchor(next);
    };
    find(false);
    if (!root || !hash) return;
    const watch = new MutationObserver(() => find(true));
    watch.observe(root, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ["data-pin"],
    });
    return () => watch.disconnect();
  }, [box, hash]);

  return anchor;
}
