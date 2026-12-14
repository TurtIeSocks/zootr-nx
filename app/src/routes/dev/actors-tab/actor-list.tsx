import { SearchInput } from "@/components/search-input";
import { cn } from "@/lib/utils";
import { ActorRow } from "@/routes/dev/actors-tab/actor-row";
import { ListControls } from "@/routes/dev/actors-tab/list-controls";
import { ShownRows, StarredRows } from "@/routes/dev/shared/actors";
import { LIST } from "@/routes/dev/styles";
import {
  type ShownActor,
  useActorRows,
  useFollowLink,
  useMapReads,
} from "@/routes/dev/use-actors";
import { useActorMapLabel } from "@/routes/dev/use-live-actors";
import { useUi } from "@/stores/ui";

/** The map's placements, searched and sorted, the starred ones on top.
 * Reads them, and where Link stands. */
export function ActorList() {
  useMapReads();
  useFollowLink();

  return (
    <>
      <ActorSearch />
      <ListControls />
      <div className={cn(LIST, "min-h-0 flex-1 pb-1")}>
        <StarredActors />
        <ShownActors />
      </div>
    </>
  );
}

/** The search over the map's placements, named for the map: a name, a
 * check or a hash, decimal or hex. */
function ActorSearch() {
  const [query, setQuery] = useUi.usePath("dev.actors.query");

  const placeholder = useActorMapLabel("Actors");

  return (
    <SearchInput
      label="Search actors"
      placeholder={placeholder}
      value={query}
      onChange={setQuery}
    />
  );
}

const actorRow = (row: ShownActor) => (
  <li key={row.placed.hash}>
    <ActorRow row={row} />
  </li>
);

function StarredActors() {
  const view = useActorRows(true);

  return (
    <StarredRows view={view} what="Actors">
      {actorRow}
    </StarredRows>
  );
}

function ShownActors() {
  const view = useActorRows(false);

  return (
    <ShownRows
      view={view}
      what="Actors"
      reading="Reading the map…"
      className="pt-1"
    >
      {actorRow}
    </ShownRows>
  );
}
