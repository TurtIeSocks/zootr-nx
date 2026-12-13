import { useEffect, useLayoutEffect, useState } from "react";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";
import { useChecks } from "@/stores/checks";

/** The picked mark, and a way to pick another or none. */
export type Pick = readonly [string | null, (hash: string | null) => void];

/** The Checks tab's pick, which the Map tab and its list share. */
const useChecksPick = (): Pick => [
  useChecks((s) => s.picked),
  (hash) => useChecks.setPath("picked", hash),
];

/** The cards to show: the picked (clicked) check's, which stays, and the
 * hovered one's beside it while the pointer's there, as the map's store
 * has it. Each sits beside its mark, found by its `data-pin` within `box`
 * after each render of the caller. `own` keeps the pick apart from the
 * Checks tab's. While a warp runs, the hovered card stays whatever the
 * pointer does. */
export function useCard(box: React.RefObject<HTMLElement | null>, own?: Pick) {
  const shared = useChecksPick();
  const [picked, setPicked] = own ?? shared;
  const store = usePanelStore();
  const { enter, leave, stay, unhover } = store.getState();
  const hover = usePanel((s) => s.hover);
  useEffect(() => stay, [stay]);
  // A pick, from a pin or a link in a card, takes the hover's place.
  // biome-ignore lint/correctness/useExhaustiveDependencies: on each new pick
  useEffect(() => store.setState({ hover: null }), [picked]);
  const hovered = hover === picked ? null : hover;
  const kept = usePanel((s) => s.hover !== null && !!s.dev.warping?.busy);
  useEffect(() => {
    if (kept) stay();
  }, [kept, stay]);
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
    enter,
    leave,
    stay,
    unhover,
    /** The picked card closes. */
    unpick: () => setPicked(null),
  };
}
