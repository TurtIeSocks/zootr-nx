import { ActorList } from "@/routes/dev/actors-tab/actor-list";
import { MapGate } from "@/routes/dev/shared/actors";

/** Every placement of the map: each one's model hidden or shown, a warp
 * beside it, and its star. */
export function ActorsTab() {
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2.5">
      <MapGate>
        <ActorList />
      </MapGate>
    </div>
  );
}
