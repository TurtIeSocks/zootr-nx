import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useChecks } from "@/stores/checks";

/** How long a hover waits before showing a card, and a card waits after
 * the pointer leaves, in ms: sweeping across pins doesn't flash them, and
 * the pointer can cross the gap onto the card. */
const SHOW = 100;
const HIDE = 200;

/** Which check's card shows, and beside what: the one hovered, else the
 * one picked (clicked), each found by its `data-pin` within `box`. */
export function useCard(box: React.RefObject<HTMLElement | null>) {
  const [picked] = useChecks.usePath("picked");
  const [hover, setHover] = useState<string | null>(null);
  const timer = useRef<number>(undefined);
  const later = (ms: number, then: () => void) => {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(then, ms);
  };
  useEffect(() => () => window.clearTimeout(timer.current), []);
  // A pick, from a pin or a link in a card, shows that check.
  // biome-ignore lint/correctness/useExhaustiveDependencies: on each new pick
  useEffect(() => setHover(null), [picked]);
  const shown = hover ?? picked;
  // Found after each render, since a level change takes its pins away.
  const [anchor, setAnchor] = useState<Element | null>(null);
  useLayoutEffect(() => {
    const el = shown
      ? (box.current?.querySelector(`[data-pin="${shown}"]`) ?? null)
      : null;
    if (el !== anchor) setAnchor(el);
  });
  return {
    shown,
    anchor,
    pinned: hover === null && picked !== null,
    /** The pointer or focus came onto `hash`'s mark. */
    enter: (hash: string) => later(SHOW, () => setHover(hash)),
    /** It left a mark or the card. */
    leave: () => later(HIDE, () => setHover(null)),
    /** It came onto the card, which stays. */
    stay: () => window.clearTimeout(timer.current),
    close: () => {
      window.clearTimeout(timer.current);
      setHover(null);
      useChecks.setPath("picked", null);
    },
  };
}
