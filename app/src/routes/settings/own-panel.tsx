import { type PropsWithChildren, useState } from "react";
import { createPanel, PanelContext } from "@/features/map-view";

/** Gives the map its own hover, apart from any other map's. */
export function OwnPanel({ children }: PropsWithChildren) {
  const [panel] = useState(() => createPanel());

  return <PanelContext value={panel}>{children}</PanelContext>;
}
