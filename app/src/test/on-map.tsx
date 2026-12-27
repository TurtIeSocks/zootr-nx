import type { ReactNode } from "react";
import { View3dContext } from "@/features/map-view/view-3d";
import { viewNow } from "@/test/both-maps";

/** The map the test runs on, with `children` on it. */
export function OnMap({ children }: { children: ReactNode }) {
  return (
    <View3dContext value={viewNow()}>
      <svg role="img" aria-label="Map">
        {children}
      </svg>
    </View3dContext>
  );
}
