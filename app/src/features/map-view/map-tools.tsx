import { useEffect } from "react";
import { AreaButton } from "@/features/map-view/area-button";
import { ClearButton } from "@/features/map-view/clear-button";
import { EditZonesButton } from "@/features/map-view/edit-zones-button";
import { JoinCard } from "@/features/map-view/join-card";
import { dropJoins } from "@/features/map-view/join-picks";
import { closeLinkDrafts } from "@/features/map-view/link-drafts";
import { LinkDraftsButton } from "@/features/map-view/link-drafts-button";
import { LinkDraftsCard } from "@/features/map-view/link-drafts-card";
import { PaintButtons } from "@/features/map-view/paint-buttons";
import { PaintCard } from "@/features/map-view/paint-card";
import { closePaint } from "@/features/map-view/paint-tool";
import { usePanel } from "@/features/map-view/panel-store";
import { PenButton } from "@/features/map-view/pen-button";
import { ReviewButton } from "@/features/map-view/review-button";
import { RulerButton } from "@/features/map-view/ruler-button";
import { RulerCard } from "@/features/map-view/ruler-card";
import { closeRuler } from "@/features/map-view/ruler-tool";
import { SelectionCard } from "@/features/map-view/selection-card";
import { closeSplit } from "@/features/map-view/split-tool";
import { useEditKeys } from "@/features/map-view/use-edit-keys";

/** The editing tools at the map's right edge while debug is on (map debug
 * tools spec, 2), their cards to the left of them. The ruler goes away with
 * them, as the pen does by itself. */
export function MapTools() {
  const debug = usePanel((s) => s.dev.on);

  useEditKeys(debug);

  useEffect(() => {
    if (debug) return;
    closeRuler();
    closePaint();
    dropJoins();
    closeSplit();
    closeLinkDrafts();
  }, [debug]);

  if (!debug) return null;

  return (
    <>
      <AreaButton />
      <PenButton />
      <PaintButtons />
      <LinkDraftsButton />
      <ReviewButton />
      <EditZonesButton />
      <RulerButton />
      <ClearButton />
      {/* Placed by the whole right edge, so a tall card fits the map, whose
       * wheel and drags go through it: `!` over the tools' own auto. */}
      <div className="pointer-events-none! absolute inset-y-0 right-full mr-2 flex w-80 flex-col justify-center gap-2 *:pointer-events-auto">
        <PaintCard />
        <LinkDraftsCard />
        <RulerCard />
        <SelectionCard />
        <JoinCard />
      </div>
    </>
  );
}
