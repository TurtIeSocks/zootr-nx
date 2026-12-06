import { useRef } from "react";
import type { Row } from "@/bindings";
import { isDone, nameOf } from "@/checks/rows";
import { statusClass } from "@/checks/status-looks";
import { SearchInput } from "@/components/search-input";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { TAG_NAMES } from "@/map/check-query";
import { useDevView } from "@/map/dev-view";
import { statusOf } from "@/map/levels";
import { useUi } from "@/stores/ui";

/** What dev mode's search reads, on hover. */
const TAGS_TIP = `Words search names. Tags search the rest:
${TAG_NAMES.map((t) => `${t}:`).join(" ")}
"a phrase" keeps words together, - leaves out`;

/** Props for {@link MapList}. */
interface MapListProps {
  /** The checks the map shows now, the search kept. */
  here: Row[];
  /** The checks no map shows, the search kept. */
  off: Row[];
  picked: string | null;
  onPick: (row: Row) => void;
  /** The pointer or focus came onto an entry, or left it. */
  onHover: (row: Row | null) => void;
}

/** Beside the map: the checks it shows now, then those no map shows, and
 * the search, kept with the window's view, that narrows them and the map. */
export function MapList({ here, off, picked, onPick, onHover }: MapListProps) {
  const dev = useDevView();
  const [query, setQuery] = useUi.usePath("map.query");
  const search = useRef<HTMLInputElement>(null);
  /** Adds `tag:` to the query, a space before it unless one is there. */
  const addTag = (name: string) => {
    setQuery(
      `${query}${query === "" || query.endsWith(" ") ? "" : " "}${name}:`,
    );
    search.current?.focus();
  };
  const entries = (rows: Row[]) =>
    rows.map((r) => (
      <li key={r.spot.hash}>
        <button
          type="button"
          aria-pressed={picked === r.spot.hash}
          data-pin={r.spot.hash}
          onPointerEnter={() => onHover(r)}
          onPointerLeave={() => onHover(null)}
          onFocus={() => onHover(r)}
          onBlur={() => onHover(null)}
          className="flex w-full items-center gap-2 px-3 py-1 text-left hover:bg-hover aria-pressed:bg-hover"
          onClick={() => onPick(r)}
        >
          <span
            aria-hidden
            className={cn(
              "size-2 shrink-0 rounded-full bg-current",
              statusClass(statusOf(r)),
              // The room hints at it: a ring like its pin's.
              r.hint && "outline-[1.5px] outline-ap-ink outline-offset-1",
            )}
          />
          <span className="truncate">{nameOf(r)}</span>
          {r.hint && <span className="sr-only">(hinted)</span>}
        </button>
      </li>
    ));
  return (
    <section
      aria-label="Checks on the map"
      className="flex min-h-0 w-64 flex-col border-line border-l"
    >
      <div className="border-line border-b p-2">
        <Tip tip={dev.on && TAGS_TIP}>
          <SearchInput
            label="Filter checks"
            // Left, as the area's badge counts, of every check here.
            placeholder={`${here.filter((r) => !isDone(r)).length} of ${here.length} left`}
            ref={search}
            value={query}
            onChange={setQuery}
            onKeyDown={(e) => e.key === "Escape" && setQuery("")}
            className="h-8 text-[13px]"
          />
        </Tip>
        {dev.on && (
          <ul aria-label="Tags" className="mt-1.5 flex flex-wrap gap-1">
            {TAG_NAMES.map((name) => (
              <li key={name}>
                <Button
                  size="sm"
                  variant="soft"
                  className="h-5 px-1.5 text-[11px]"
                  onClick={() => addTag(name)}
                >
                  {name}:
                </Button>
              </li>
            ))}
          </ul>
        )}
      </div>
      <Heading>On the map ({here.length})</Heading>
      <ul
        aria-label="Here"
        className="min-h-0 flex-1 overflow-auto text-[13px]"
      >
        {entries(here)}
      </ul>
      {off.length > 0 && (
        // Its own list with its own scroll, so it stays in view however
        // long the list above runs.
        <>
          <Heading className="border-t">Not on the map ({off.length})</Heading>
          <ul
            aria-label="Not on the map"
            className="max-h-[40%] min-h-0 shrink-0 overflow-auto text-[13px]"
          >
            {entries(off)}
          </ul>
        </>
      )}
    </section>
  );
}

/** Props for {@link Heading}. */
interface HeadingProps {
  children: React.ReactNode;
  className?: string;
}

/** A section's name in the list, over its entries. */
function Heading({ children, className }: HeadingProps) {
  return (
    <h3
      className={cn(
        "border-line border-b bg-surface-sunken px-3 py-1.5 font-medium text-ink-muted text-xs",
        className,
      )}
    >
      {children}
    </h3>
  );
}
