import { Star } from "lucide-react";
import { SearchInput } from "@/components/search-input";
import { cn } from "@/lib/utils";
import { warpBeside } from "@/routes/dev/requests";
import {
  ActorText,
  ShownRows,
  StarredRows,
  TeleportSpot,
} from "@/routes/dev/shared/actors";
import { StarRow } from "@/routes/dev/shared/stars";
import { SortToggle } from "@/routes/dev/sort-toggle";
import { useStar } from "@/routes/dev/stars";
import { LIST } from "@/routes/dev/styles";
import {
  type ShownActor,
  useActorRows,
  useLinkReads,
  useMapReads,
} from "@/routes/dev/use-actors";
import { named, useActorMapLabel } from "@/routes/dev/use-live-actors";
import { useUi } from "@/stores/ui";

/** The map's placements, searched and sorted, the starred ones on top, a
 * click warping Link to the spot picked by one. Warp's list
 * (`list="warp"`) also picks that spot. Reads them, and Link's position
 * while the list sorts by it. */
export function MapActors({ list }: ListProps) {
  useMapReads();
  useLinkReads(list);

  return (
    <>
      <div className="flex items-center gap-2">
        <ActorSearch />
        <SortToggle list={list} />
      </div>
      {list === "warp" && <TeleportSpot />}
      <div className={cn(LIST, "min-h-0 flex-1 pb-1")}>
        <StarredActors list={list} />
        <ShownActors list={list} />
      </div>
    </>
  );
}

interface ListProps {
  list: "warp" | "all";
}

/** The search over the map's placements, named for the map. */
function ActorSearch() {
  const [query, setQuery] = useUi.usePath("dev.teleport.actors");

  const placeholder = useActorMapLabel("Actors");

  return (
    <SearchInput
      label="Search actors"
      placeholder={placeholder}
      boxClassName="flex-1"
      value={query}
      onChange={setQuery}
    />
  );
}

const actorRow = (row: ShownActor) => (
  <li key={row.placed.hash}>
    <ActorRowView row={row} />
  </li>
);

function StarredActors({ list }: ListProps) {
  const view = useActorRows(list, true);

  return (
    <StarredRows view={view} what="Actors">
      {actorRow}
    </StarredRows>
  );
}

function ShownActors({ list }: ListProps) {
  const view = useActorRows(list, false);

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

/** A placement: a click warps Link to the spot picked in Warp by it,
 * its tag telling it from its actor's other placements. Its star, shown on
 * hover or once starred, stars it. */
function ActorRowView({ row: { placed, tag, distance } }: { row: ShownActor }) {
  const { on, toggle } = useStar("actors", placed.hash);

  const name = named(placed.actor, tag);

  return (
    <StarRow
      star={{ name, on, onToggle: toggle }}
      onClick={() => void warpBeside(placed.actor, placed.hash)}
    >
      {on && <Star className="fill-gold text-gold" />}
      <ActorText
        actor={placed.actor}
        check={placed.check}
        tag={tag}
        note={distance === undefined ? undefined : `${distance.toFixed(1)} m`}
      />
    </StarRow>
  );
}
