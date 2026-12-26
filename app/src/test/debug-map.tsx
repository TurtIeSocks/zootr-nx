import type { ReactNode } from "react";
import { OFF } from "@/features/map-view/dev-view";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";

/** A map for tests, `children` drawn on it, with debug `on` or off. */
export function DebugMap({
  on = true,
  children,
}: {
  on?: boolean;
  children: ReactNode;
}) {
  return (
    <PanelContext value={createPanel({ dev: { ...OFF, on } })}>
      <svg role="img" aria-label="map">
        {children}
      </svg>
    </PanelContext>
  );
}
