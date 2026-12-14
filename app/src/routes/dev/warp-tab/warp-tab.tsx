import { MapActors } from "@/routes/dev/map-actors";
import { MapGate } from "@/routes/dev/shared/actors";
import { InnerTabs } from "@/routes/dev/shared/inner-tabs";
import { Places } from "@/routes/dev/warp-tab/places";
import { useUi } from "@/stores/ui";

/** Warp's tabs. */
const TABS = [
  { id: "places", label: "Places" },
  { id: "actors", label: "Actors in Map" },
] as const;

/** Teleport to an arrival point, or warp beside an actor of the map. */
export function WarpTab() {
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2.5">
      <InnerTabs label="Warp to" path="dev.teleport.tab" options={TABS} />
      <WarpBody />
    </div>
  );
}

/** The open one of Warp's tabs. */
function WarpBody() {
  const places = useUi((s) => s.dev.teleport.tab === "places");

  return places ? (
    <Places />
  ) : (
    <MapGate>
      <MapActors list="warp" />
    </MapGate>
  );
}
