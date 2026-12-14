import { Nearby } from "@/routes/dev/actors-tab/nearby";
import { MapActors } from "@/routes/dev/map-actors";
import { MapGate } from "@/routes/dev/shared/actors";
import { InnerTabs } from "@/routes/dev/shared/inner-tabs";
import { useUi } from "@/stores/ui";

/** Actors' tabs. */
const TABS = [
  { id: "nearby", label: "Nearby" },
  { id: "all", label: "All in Map" },
] as const;

/** The live actors nearest Link, each one's model hidden or shown with a
 * click, or every placement of the map, each a warp away. */
export function ActorsTab() {
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2.5">
      <InnerTabs label="Actors" path="dev.actors.tab" options={TABS} />
      <MapGate>
        <ActorsBody />
      </MapGate>
    </div>
  );
}

/** The open one of Actors' tabs. */
function ActorsBody() {
  const nearby = useUi((s) => s.dev.actors.tab === "nearby");

  return nearby ? <Nearby /> : <MapActors list="all" />;
}
