import type { ComponentProps } from "react";
import { OutlineLayer } from "@/features/map-view/outline-layer";
import { PenLayer } from "@/features/map-view/pen-layer";
import { ZoneCorners } from "@/features/map-view/zone-corners";

/** What zones are drawn and changed with, over the map's marks: the same on
 * both maps. */
export function MapEdits(where: ComponentProps<typeof ZoneCorners>) {
  return (
    <>
      <ZoneCorners {...where} />
      <PenLayer {...where} />
      <OutlineLayer {...where} />
    </>
  );
}
