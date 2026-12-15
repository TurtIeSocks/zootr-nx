import { Search } from "lucide-react";
import {
  type Dispatch,
  type SetStateAction,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
} from "react";
import type { Area, MapState } from "@/bindings";
import { Marked } from "@/components/palette/marked";
import { GLASS } from "@/features/map-view/glass";
import {
  areaOf,
  isDungeon,
  isRoom,
  type Level,
  levelFor,
  oneEach,
} from "@/lib/map/levels";
import { hasAll, words } from "@/lib/matching";
import { cn } from "@/lib/utils";
import type { MapPlace } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** Props for {@link AreaSearch}. */
interface AreaSearchProps {
  /** Where the map is drawn, which the search is kept under. */
  place: MapPlace;
  state: MapState;
  level: Level;
  onLevel: (level: Level) => void;
}

/** The areas whose names hold every word of `query`, by name. */
const foundIn = (areas: Area[], query: string) =>
  areas
    .filter((a) => a.frame && hasAll(a.label, words(query)))
    .sort((a, b) => a.label.localeCompare(b.label));

/** A frosted pill over the map's top that names the level shown. A click
 * or focus searches the areas: ↑↓ move, ↵ opens, esc leaves. */
export function AreaSearch({ place, state, level, onLevel }: AreaSearchProps) {
  const id = useId();
  const input = useRef<HTMLInputElement>(null);

  const [at, setAt] = useState(0);

  const go = (a: Area | undefined) => {
    if (!a) return;
    onLevel(levelFor(state, a, level.age));
    input.current?.blur();
  };
  const title = areaOf(state, level)?.label ?? "World map";

  // A room both ages hold is found once.
  const areas = useMemo(
    () => oneEach(state, state.areas, level.age),
    [state, level.age],
  );

  useEffect(() => {
    // Optional: jsdom lacks it.
    document
      .getElementById(`${id}-${at}`)
      ?.scrollIntoView?.({ block: "nearest" });
  }, [id, at]);

  return (
    <div className="map-control absolute top-3 left-1/2 z-10 -translate-x-1/2">
      <div
        className={cn(
          GLASS,
          "flex h-8 w-[min(20rem,calc(100vw-8rem))] items-center gap-2 rounded-full px-3",
        )}
      >
        <Search className="size-4 shrink-0 text-ink-muted" />
        <SearchInput
          place={place}
          areas={areas}
          id={id}
          input={input}
          name={title}
          at={at}
          setAt={setAt}
          onGo={go}
        />
      </div>
      <AreaList
        place={place}
        areas={areas}
        id={id}
        at={at}
        setAt={setAt}
        onGo={go}
      />
    </div>
  );
}

/** Props for {@link SearchInput}. */
interface SearchInputProps {
  place: MapPlace;
  areas: Area[];
  id: string;
  input: React.RefObject<HTMLInputElement | null>;
  /** The level shown, which the input names while it isn't searching. */
  name: string;
  at: number;
  setAt: Dispatch<SetStateAction<number>>;
  onGo: (area: Area | undefined) => void;
}

/** The search box. Subscribes to what is typed and whether it has focus. */
function SearchInput({
  place,
  areas,
  id,
  input,
  name,
  at,
  setAt,
  onGo,
}: SearchInputProps) {
  const query = useShell((s) => s.pages?.mapView?.[place]?.query ?? "");
  const open = useShell((s) => s.pages?.mapView?.[place]?.open ?? false);

  return (
    <input
      ref={input}
      type="search"
      aria-label="Find an area"
      aria-controls={`${id}-list`}
      placeholder={open ? "Find an area" : name}
      value={query}
      onFocus={() => useShell.setPath(`pages.mapView.${place}.open`, true)}
      onBlur={() => {
        useShell.setPath(`pages.mapView.${place}.open`, false);
        useShell.setPath(`pages.mapView.${place}.query`, "");
        setAt(0);
      }}
      onChange={(e) => {
        useShell.setPath(`pages.mapView.${place}.query`, e.target.value);
        setAt(0);
      }}
      onKeyDown={(e) => {
        // Only these keys need the list.
        const found =
          e.key === "ArrowDown" || e.key === "Enter"
            ? foundIn(
                areas,
                useShell.getState().pages?.mapView?.[place]?.query ?? "",
              )
            : [];
        if (e.key === "ArrowDown")
          setAt((i) => Math.min(i + 1, found.length - 1));
        else if (e.key === "ArrowUp") setAt((i) => Math.max(i - 1, 0));
        else if (e.key === "Enter") onGo(found[at]);
        else if (e.key === "Escape") input.current?.blur();
        else return;
        e.preventDefault();
      }}
      className="min-w-0 flex-1 truncate bg-transparent font-medium text-ink text-sm outline-none placeholder:text-ink focus:placeholder:text-ink-muted"
    />
  );
}

/** Props for {@link AreaList}. */
interface AreaListProps {
  place: MapPlace;
  areas: Area[];
  id: string;
  at: number;
  setAt: Dispatch<SetStateAction<number>>;
  onGo: (area: Area | undefined) => void;
}

/** The areas the search found, while it has focus. Subscribes to what is
 * typed and whether the search has focus. */
function AreaList({ place, areas, id, at, setAt, onGo }: AreaListProps) {
  const query = useShell((s) => s.pages?.mapView?.[place]?.query ?? "");
  const open = useShell((s) => s.pages?.mapView?.[place]?.open ?? false);

  const ws = words(query);

  const found = useMemo(() => foundIn(areas, query), [areas, query]);

  if (!open || found.length === 0) return null;

  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset is for form controls, this groups the results
    <div
      id={`${id}-list`}
      role="group"
      aria-label="Areas"
      className={cn(
        GLASS,
        "absolute top-10 left-1/2 flex max-h-72 w-full -translate-x-1/2 flex-col overflow-auto rounded-lg p-1",
      )}
    >
      {found.map((a, i) => (
        <button
          key={a.name}
          id={`${id}-${i}`}
          type="button"
          tabIndex={-1}
          aria-current={i === at}
          // Before the input's blur closes the list.
          onMouseDown={(e) => e.preventDefault()}
          onMouseMove={() => setAt(i)}
          onClick={() => onGo(a)}
          className="flex cursor-pointer items-center justify-between gap-2 rounded-md px-2 py-1 text-left text-ink-muted text-sm aria-current:bg-hover aria-current:text-ink"
        >
          <Marked text={a.label} words={ws} />
          {isDungeon(a) && (
            <span className="shrink-0 text-xs">
              {isRoom(a) ? "Room" : "Dungeon"}
            </span>
          )}
        </button>
      ))}
    </div>
  );
}
