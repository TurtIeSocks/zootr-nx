import { Segmented } from "@/components/ui/segmented";
import { Nearby } from "@/dev/actors-tab/nearby";
import { MapActors } from "@/dev/map-actors";
import { MapGate } from "@/dev/shared/actors";
import { useUi } from "@/stores/ui";

/** Actors' tabs. */
const TABS: { id: "nearby" | "all"; label: string }[] = [
  { id: "nearby", label: "Nearby" },
  { id: "all", label: "All in Map" },
];

/** The live actors nearest Link, each one's model hidden or shown with a
 * click, or every placement of the map, each a warp away. */
export function ActorsTab() {
  const [tab, setTab] = useUi.usePath("dev.actors.tab");
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2.5">
      <Segmented
        aria-label="Actors"
        full
        options={TABS}
        value={tab}
        onValueChange={setTab}
      />
      <MapGate>
        {tab === "nearby" ? <Nearby /> : <MapActors list="all" />}
      </MapGate>
    </div>
  );
}
