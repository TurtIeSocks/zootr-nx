import { useLayoutEffect, useRef, useState } from "react";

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
    const find = () => {
      const next = hash
        ? (root?.querySelector(`[data-pin="${hash}"]`) ?? null)
        : null;
      if (next === shown.current) return;
      shown.current = next;
      setAnchor(next);
    };
    find();
    if (!root || !hash) return;
    const watch = new MutationObserver(find);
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
