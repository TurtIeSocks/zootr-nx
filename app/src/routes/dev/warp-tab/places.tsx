import { CornerDownRight, History, Star } from "lucide-react";
import type { ReactNode } from "react";
import type { Arrival } from "@/bindings";
import { SearchInput } from "@/components/search-input";
import { cn } from "@/lib/utils";
import { warpTo } from "@/routes/dev/requests";
import { GroupHead } from "@/routes/dev/shared/cards";
import { StarRow } from "@/routes/dev/shared/stars";
import { toggled } from "@/routes/dev/stars";
import { LIST } from "@/routes/dev/styles";
import {
  useRecent,
  useShown,
  useStarred,
} from "@/routes/dev/warp-tab/use-places";
import { useUi } from "@/stores/ui";

/** Starred and recent places, then every arrival point for Link's age by
 * area, the area Link is in first, a click teleporting there. */
export function Places() {
  return (
    <>
      <PlaceSearch />
      <div className={cn(LIST, "min-h-0 flex-1 pb-1")}>
        <StarredAreas />
        <RecentAreas />
        <ShownAreas />
      </div>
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

function StarredAreas() {
  const starred = useStarred();

  return <PlaceGroup title="Starred" spots={starred} kind="starred" />;
}

function RecentAreas() {
  const recent = useRecent();

  return <PlaceGroup title="Recent" spots={recent} kind="recent" />;
}

function ShownAreas() {
  const shown = useShown();

  return (
    <>
      {shown.map((a) => (
        <PlaceGroup key={a.area} title={a.area} spots={a.spots} kind="area" />
      ))}
      {shown.length === 0 && (
        <p className="px-3 py-2 text-ink-faint text-xs">No places match</p>
      )}
    </>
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
  spots: Arrival[];
  kind: "starred" | "recent" | "area";
}) {
  if (spots.length === 0) return null;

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
 * starred, stars it. Its tip is the game's own name for it. */
function PlaceRow({
  spot,
  mixed,
  children,
}: {
  spot: Arrival;
  mixed: boolean;
  children: ReactNode;
}) {
  const on = useUi((s) => s.dev.starred.includes(spot.place));

  return (
    <StarRow
      star={{
        name: spot.name,
        on,
        onToggle: () =>
          useUi.setPath("dev.starred", (s) => toggled(s, spot.place)),
      }}
      tip={spot.place}
      onClick={() => void warpTo(spot)}
    >
      {on ? <Star className="fill-gold text-gold" /> : children}
      <span className="truncate">{spot.name}</span>
      {mixed && spot.area && (
        <span className="truncate text-ink-faint">{spot.area}</span>
      )}
    </StarRow>
  );
}
