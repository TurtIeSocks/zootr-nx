import { useEffect } from "react";
import { AreaButton } from "@/features/map-view/area-button";
import { ClearButton } from "@/features/map-view/clear-button";
import { EditZonesButton } from "@/features/map-view/edit-zones-button";
import { usePanel } from "@/features/map-view/panel-store";
import { PenButton } from "@/features/map-view/pen-button";
import { RulerButton } from "@/features/map-view/ruler-button";
import { RulerCard } from "@/features/map-view/ruler-card";
import { closeRuler } from "@/features/map-view/ruler-tool";
import { SelectionCard } from "@/features/map-view/selection-card";
import { useEditKeys } from "@/features/map-view/use-edit-keys";
import { useThree } from "@/features/map-view/use-three";

/** The editing tools at the map's right edge while debug is on (map debug
 * tools spec, 2), their cards to the left of them. The ruler goes away with
 * them, as the pen does by itself. In 3D there's nothing drawn yet for
 * those that work on zones and distances. */
export function MapTools() {
  const debug = usePanel((s) => s.dev.on);

  const three = useThree();

  useEditKeys(debug);

  useEffect(() => {
    if (!debug || three) closeRuler();
  }, [debug, three]);

  if (!debug) return null;

  return (
    <>
      <AreaButton />
      {!three && (
        <>
          <PenButton />
          <EditZonesButton />
          <RulerButton />
        </>
      )}
      <ClearButton />
      {/* Placed by the whole right edge, so a tall card fits the map, whose
       * wheel and drags go through it: `!` over the tools' own auto. */}
      <div className="pointer-events-none! absolute inset-y-0 right-full mr-2 flex w-80 flex-col justify-center gap-2 *:pointer-events-auto">
        <RulerCard />
        <SelectionCard />
      </div>
    </>
  );
}
