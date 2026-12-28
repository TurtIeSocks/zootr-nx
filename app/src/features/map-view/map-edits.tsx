import type { ComponentProps } from "react";
import { LinkDraftsLayer } from "@/features/map-view/link-drafts-layer";
import { OutlineLayer } from "@/features/map-view/outline-layer";
import { PenLayer } from "@/features/map-view/pen-layer";
import { useLevels } from "@/features/map-view/shown-levels";
import { ZoneCorners } from "@/features/map-view/zone-corners";

/** What zones are drawn and changed with, over the map's marks: the same on
 * both maps. */
export function MapEdits(where: ComponentProps<typeof ZoneCorners>) {
  const levels = useLevels(where.level);

  return (
    <>
      {levels.map((level) => (
        <ZoneCorners key={level.floor} {...where} level={level} />
      ))}
      <LinkDraftsLayer {...where} />
      <PenLayer {...where} />
      <OutlineLayer {...where} />
    </>
  );
}
