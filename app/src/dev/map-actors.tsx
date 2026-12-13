import { Star } from "lucide-react";
import { SearchInput } from "@/components/search-input";
import { warpBeside } from "@/dev/requests";
import { ActorList, ActorText, TeleportSpot } from "@/dev/shared/actors";
import { StarRow } from "@/dev/shared/stars";
import { SortToggle } from "@/dev/sort-toggle";
import { useStar } from "@/dev/stars";
import { type ShownActor, useActorRows } from "@/dev/use-actors";
import { named, useActorMapLabel } from "@/dev/use-live-actors";
import { useUi } from "@/stores/ui";

/** The map's placements, searched and sorted, the starred ones on top, a
 * click warping Link to the spot picked by one. Warp's list
 * (`list="warp"`) also picks that spot. */
export function MapActors({ list }: { list: "warp" | "all" }) {
  return (
    <>
      <div className="flex items-center gap-2">
        <ActorSearch />
        <SortToggle list={list} />
      </div>
      {list === "warp" && <TeleportSpot />}
      <ActorLists list={list} />
    </>
  );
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

/** The starred placements of this map, then every one matching the
 * search, in the list's order. Or why there are none to show. */
function ActorLists({ list }: { list: "warp" | "all" }) {
  const view = useActorRows(list);

  return (
    <ActorList
      view={view}
      what="Actors"
      reading="Reading the map…"
      className="pt-1"
    >
      {(row) => (
        <li key={row.placed.hash}>
          <ActorRowView row={row} />
        </li>
      )}
    </ActorList>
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
