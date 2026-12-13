import { Star } from "lucide-react";
import { useMemo } from "react";
import { SearchInput } from "@/components/search-input";
import { warpBeside } from "@/dev/requests";
import { ActorText, ListNote, TeleportSpot } from "@/dev/shared/actors";
import { GroupHead } from "@/dev/shared/cards";
import { StarRow } from "@/dev/shared/stars";
import { distance, sortRows, useLinkPos } from "@/dev/sort";
import { SortToggle } from "@/dev/sort-toggle";
import { useStar, useStars } from "@/dev/stars";
import { LIST } from "@/dev/styles";
import { type ActorRow, useActors } from "@/dev/use-actors";
import { named, useActorMapLabel } from "@/dev/use-live-actors";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui";

/** The map's placements, searched and sorted, the starred ones on top, a
 * click warping Link to the spot picked by one. Warp's list
 * (`list="warp"`) also picks that spot. */
export function MapActors({ list }: { list: "warp" | "all" }) {
  const [query, setQuery] = useUi.usePath("dev.teleport.actors");
  const placeholder = useActorMapLabel("Actors");

  return (
    <>
      <div className="flex items-center gap-2">
        <SearchInput
          label="Search actors"
          placeholder={placeholder}
          boxClassName="flex-1"
          value={query}
          onChange={setQuery}
        />
        <SortToggle list={list} />
      </div>
      {list === "warp" && <TeleportSpot />}
      <ActorLists list={list} />
    </>
  );
}

/** A row as the list shows it: the placement, its tag, and how far it's
 * placed from Link when that's known and the list sorts by it. */
interface Shown extends ActorRow {
  distance?: number;
}

/** The starred placements of this map, then every one matching the
 * search, in the list's order. Or why there are none to show. */
function ActorLists({ list }: { list: "warp" | "all" }) {
  const actors = useActors();
  const sort = useUi((s) => s.dev.sort[list]);
  const link = useLinkPos(sort === "near");
  const stars = useStars("actors");
  const label = useActorMapLabel("Actors");

  const note = (text: string) => <ListNote>{text}</ListNote>;
  const rows = useMemo(
    () =>
      sortRows(
        (actors.status === "ok" ? actors.rows : []).map(
          (r): Shown => ({
            ...r,
            distance:
              sort === "near" ? distance(link, r.placed.pos) : undefined,
          }),
        ),
        sort,
        (r) => ({ name: r.placed.actor, tag: r.tag, distance: r.distance }),
      ),
    [actors, sort, link],
  );
  const starred = useMemo(
    () => rows.filter((r) => stars.list.includes(r.placed.hash)),
    [rows, stars.list],
  );
  const rowsOf = (shown: Shown[]) =>
    shown.map((row) => (
      <li key={row.placed.hash}>
        <ActorRowView row={row} />
      </li>
    ));

  return (
    <div className={cn(LIST, "min-h-0 flex-1 pb-1")}>
      {starred.length > 0 && (
        <>
          <GroupHead title="Starred" count={starred.length} />
          <ul aria-label="Starred actors">{rowsOf(starred)}</ul>
        </>
      )}
      <ul aria-label={label} className="pt-1">
        {actors.status === "error"
          ? note(actors.error)
          : actors.status === "loading"
            ? note("Reading the map…")
            : rows.length === 0
              ? note("No actors match")
              : rowsOf(rows)}
      </ul>
    </div>
  );
}

/** A placement: a click warps Link to the spot picked in Warp by it,
 * its tag telling it from its actor's other placements. Its star, shown on
 * hover or once starred, stars it. */
function ActorRowView({ row: { placed, tag, distance } }: { row: Shown }) {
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
