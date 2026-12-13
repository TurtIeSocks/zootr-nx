import { Segmented } from "@/components/ui/segmented";
import { MapActors } from "@/dev/map-actors";
import { MapGate } from "@/dev/shared/actors";
import { Places } from "@/dev/warp-tab/places";
import { useUi } from "@/stores/ui";

/** Warp's tabs. */
const TABS: { id: "places" | "actors"; label: string }[] = [
  { id: "places", label: "Places" },
  { id: "actors", label: "Actors in Map" },
];

/** Teleport to an arrival point, or warp beside an actor of the map. */
export function WarpTab() {
  const [tab, setTab] = useUi.usePath("dev.teleport.tab");
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2.5">
      <Segmented
        aria-label="Warp to"
        full
        options={TABS}
        value={tab}
        onValueChange={setTab}
      />
      {tab === "places" ? (
        <Places />
      ) : (
        <MapGate>
          <MapActors list="warp" />
        </MapGate>
      )}
    </div>
  );
}
