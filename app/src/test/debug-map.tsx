import type { ReactNode } from "react";
import type { DevLogic } from "@/bindings";
import { OFF } from "@/features/map-view/dev-view";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";

/** A map for tests, `children` drawn on it, with debug `on` or off. Its rooms
 * are read once for each `version` of the logic. */
export function DebugMap({
  on = true,
  version = 0,
  children,
}: {
  on?: boolean;
  version?: number;
  children: ReactNode;
}) {
  const logic = { version } as DevLogic;

  return (
    <PanelContext value={createPanel({ dev: { ...OFF, on, logic } })}>
      <svg role="img" aria-label="map">
        {children}
      </svg>
    </PanelContext>
  );
}
