import { useEffect, useRef } from "react";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";

/** The hovered mark's hash, unless it's `picked`, which shows its own
 * card. It owns what the hover needs: a pick takes the hover's place, the
 * hovered card stays while a warp runs with a hover, and leaving the
 * card's host stops any hover waiting to show or hide. */
export function useHovered(picked: string | null) {
  const store = usePanelStore();

  const { stay } = store.getState();

  const hover = usePanel((s) => s.hover);

  useEffect(() => stay, [stay]);

  const last = useRef<string | null | undefined>(undefined);

  useEffect(() => {
    if (last.current === picked) return;
    last.current = picked;
    store.setState({ hover: null });
  });

  const kept = usePanel((s) => s.hover !== null && !!s.dev.warping?.busy);

  useEffect(() => {
    if (kept) stay();
  }, [kept, stay]);

  return hover === picked ? null : hover;
}
