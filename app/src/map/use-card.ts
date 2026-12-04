import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useChecks } from "@/stores/checks";

/** How long a hover waits before showing a card, and a card waits after
 * the pointer leaves, in ms: sweeping across pins doesn't flash them, and
 * the pointer can cross the gap onto the card. */
const SHOW = 100;
const HIDE = 200;

/** The picked mark, and a way to pick another or none. */
export type Pick = readonly [string | null, (hash: string | null) => void];

/** The Checks tab's pick, which the Map tab and its list share. */
const useChecksPick = (): Pick => [
  useChecks.usePath("picked")[0],
  (hash) => useChecks.setPath("picked", hash),
];

/** The cards to show: the picked (clicked) check's, which stays, and the
 * hovered one's beside it while the pointer's there. Each sits beside its
 * mark, found by its `data-pin` within `box`. `own` keeps the pick apart
 * from the Checks tab's. While `held` (a warp running), the hovered card
 * stays whatever the pointer does. */
export function useCard(
  box: React.RefObject<HTMLElement | null>,
  own?: Pick,
  held = false,
) {
  const shared = useChecksPick();
  const [picked, setPicked] = own ?? shared;
  const [hover, setHover] = useState<string | null>(null);
  const timer = useRef<number>(undefined);
  const later = (ms: number, then: () => void) => {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(then, ms);
  };
  useEffect(() => () => window.clearTimeout(timer.current), []);
  // A pick, from a pin or a link in a card, takes the hover's place.
  // biome-ignore lint/correctness/useExhaustiveDependencies: on each new pick
  useEffect(() => setHover(null), [picked]);
  const hovered = hover === picked ? null : hover;
  const kept = held && hover !== null;
  useEffect(() => {
    if (kept) window.clearTimeout(timer.current);
  }, [kept]);
  // Found after each render, since a level change takes its pins away.
  const [anchors, setAnchors] = useState<[Element | null, Element | null]>([
    null,
    null,
  ]);
  useLayoutEffect(() => {
    const find = (hash: string | null) =>
      hash
        ? (box.current?.querySelector(`[data-pin="${hash}"]`) ?? null)
        : null;
    const next = [find(picked), find(hovered)] as const;
    if (next[0] !== anchors[0] || next[1] !== anchors[1])
      setAnchors([next[0], next[1]]);
  });
  return {
    picked: { hash: picked, anchor: anchors[0] },
    hovered: { hash: hovered, anchor: anchors[1] },
    /** The pointer or focus came onto `hash`'s mark. */
    enter: (hash: string) => {
      if (!kept) later(SHOW, () => setHover(hash));
    },
    /** It left a mark or the hovered card. */
    leave: () => {
      if (!kept) later(HIDE, () => setHover(null));
    },
    /** It came onto the hovered card, which stays. */
    stay: () => window.clearTimeout(timer.current),
    /** The hovered card goes at once. */
    unhover: () => {
      window.clearTimeout(timer.current);
      setHover(null);
    },
    /** The picked card closes. */
    unpick: () => setPicked(null),
  };
}
