import { MapPin, Star } from "lucide-react";
import { type PropsWithChildren, type ReactNode, useMemo } from "react";
import { SearchInput } from "@/components/search-input";
import { SpotSplit } from "@/components/spot-split";
import { GroupHead } from "@/dev/dev-card";
import { warpBeside } from "@/dev/requests";
import { distance, sortRows, useLinkPos } from "@/dev/sort";
import { SortToggle } from "@/dev/sort-toggle";
import { StarRow } from "@/dev/star-button";
import { useStar, useStars } from "@/dev/stars";
import { LIST } from "@/dev/styles";
import { type ActorRow, useActors } from "@/dev/use-actors";
import { named } from "@/dev/use-live-actors";
import { cn } from "@/lib/utils";
import { useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";

/** Props for {@link ActorText}. */
interface ActorTextProps {
  actor: string;
  /** The check it is, said first with the actor after it, muted. */
  check?: string | null;
  /** What tells it from its actor's other placements. */
  tag?: string | null;
  /** Said at the row's end: how far away, or why it can't be used. */
  note?: string;
  /** Struck through, as a hidden actor is. */
  struck?: boolean;
}

/** A row's actor, tag and note, after its leading mark. */
export function ActorText({ actor, check, tag, note, struck }: ActorTextProps) {
  return (
    <>
      <span className={cn("truncate", struck && "line-through")}>
        {check ?? actor}
      </span>
      {check && (
        <span
          className={cn("truncate text-ink-faint", struck && "line-through")}
        >
          {actor}
        </span>
      )}
      {tag && (
        <span
          className={cn("truncate text-ink-faint", struck && "line-through")}
        >
          {tag}
        </span>
      )}
      {note && (
        <span className="ml-auto shrink-0 text-ink-faint tabular-nums">
          {note}
        </span>
      )}
    </>
  );
}

/** A faint line in a list, in place of its rows: loading, an error, no
 * match. */
export function ListNote({ children }: { children: ReactNode }) {
  return <li className="px-3 py-1 text-ink-faint text-xs">{children}</li>;
}

/** Its children, once the game says which map Link is on. */
export function MapGate({ children }: PropsWithChildren) {
  const [map] = useDev.usePath("game.state.map");

  if (!map) {
    return <p className="text-ink-faint text-xs">Waiting for the map</p>;
  }
  return children;
}

/** The map's placements, searched and sorted, the starred ones on top, a
 * click warping Link to the spot picked by one. Warp's list
 * (`list="warp"`) also picks that spot. */
export function MapActors({ list }: { list: "warp" | "all" }) {
  const [query, setQuery] = useUi.usePath("dev.teleport.actors");
  const [map] = useDev.usePath("game.state.map");

  return (
    <>
      <div className="flex items-center gap-2">
        <SearchInput
          label="Search actors"
          placeholder={`Actors in ${map}`}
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

/** The spot by an actor Link warps to. A row's click warps, so the lead
 * only shows the spot, and opens the menu. */
export function TeleportSpot() {
  return (
    <div className="flex items-center gap-2">
      <SpotSplit label={(spot) => `Side: ${spot}`} icon={MapPin} />
    </div>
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
  const [map] = useDev.usePath("game.state.map");
  const actors = useActors();
  const [sort] = useUi.usePath(`dev.sort.${list}`);
  const link = useLinkPos(sort === "near");
  const stars = useStars("actors");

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
      <ul aria-label={`Actors in ${map}`} className="pt-1">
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
