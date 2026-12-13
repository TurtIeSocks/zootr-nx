import { CornerDownRight, History, Star } from "lucide-react";
import type { ReactNode } from "react";
import { SearchInput } from "@/components/search-input";
import { area, type Spot } from "@/dev/areas";
import { warpTo } from "@/dev/requests";
import { GroupHead } from "@/dev/shared/cards";
import { StarRow } from "@/dev/shared/stars";
import { toggled } from "@/dev/stars";
import { LIST } from "@/dev/styles";
import { usePlaces } from "@/dev/warp-tab/use-places";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui";

/** Starred and recent places, then every arrival point for Link's age by
 * area, the area Link is in first, a click teleporting there. */
export function Places() {
  return (
    <>
      <PlaceSearch />
      <PlaceList />
    </>
  );
}

/** The places search box. Subscribes to the search text it writes. */
function PlaceSearch() {
  const [query, setQuery] = useUi.usePath("dev.teleport.places");
  return (
    <SearchInput
      label="Search places"
      placeholder="Area or entrance"
      value={query}
      onChange={setQuery}
    />
  );
}

/** The scrolling list of starred, recent and area groups. Subscribes,
 * through `usePlaces`, to what it lists. */
function PlaceList() {
  const { stars, lately, shown } = usePlaces();
  return (
    <div className={cn(LIST, "min-h-0 flex-1 pb-1")}>
      {stars.length > 0 && (
        <PlaceGroup title="Starred" spots={stars} kind="starred" />
      )}
      {lately.length > 0 && (
        <PlaceGroup title="Recent" spots={lately} kind="recent" />
      )}
      {shown.map((a) => (
        <PlaceGroup key={a.area} title={a.area} spots={a.spots} kind="area" />
      ))}
      {shown.length === 0 && (
        <p className="px-3 py-2 text-ink-faint text-xs">No places match</p>
      )}
    </div>
  );
}

/** A group of places under its heading. Starred and Recent show each
 * one's area too, since they mix areas. */
function PlaceGroup({
  title,
  spots,
  kind,
}: {
  title: string;
  spots: Spot[];
  kind: "starred" | "recent" | "area";
}) {
  const one = kind === "area";
  return (
    <div>
      <GroupHead title={title} count={spots.length} sticky={one} />
      <ul aria-label={title}>
        {spots.map((s) => (
          <li key={s.place}>
            <PlaceRow spot={s} mixed={!one}>
              {kind === "recent" ? <History /> : one && <CornerDownRight />}
            </PlaceRow>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** A place: a click teleports there; its star, shown on hover or once
 * starred, stars it. */
function PlaceRow({
  spot,
  mixed,
  children,
}: {
  spot: Spot;
  mixed: boolean;
  children: ReactNode;
}) {
  const on = useUi((s) => s.dev.starred.includes(spot.place));

  return (
    <StarRow
      star={{
        name: spot.spot,
        on,
        onToggle: () =>
          useUi.setPath("dev.starred", (s) => toggled(s, spot.place)),
      }}
      onClick={() => void warpTo(spot)}
    >
      {on ? <Star className="fill-gold text-gold" /> : children}
      <span className="truncate">{spot.spot}</span>
      {mixed && (
        <span className="truncate text-ink-faint">{area(spot.map)}</span>
      )}
    </StarRow>
  );
}
