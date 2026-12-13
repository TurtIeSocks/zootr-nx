import { memo, useMemo, useRef } from "react";
import type { Row } from "@/bindings";
import { SearchInput } from "@/components/search-input";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import { TAG_NAMES } from "@/features/map-view/check-query";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";
import { isDone, nameOf } from "@/lib/checks/rows";
import { statusClass } from "@/lib/checks/status-looks";
import { offMap, rowsOn, statusOf } from "@/lib/map/levels";
import { cn } from "@/lib/utils";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

/** What dev mode's search reads, on hover. */
const TAGS_TIP = `Words search names. Tags search the rest:
${TAG_NAMES.map((t) => `${t}:`).join(" ")}
"a phrase" keeps words together, - leaves out`;

/** Picks a check, as the Checks tab does. */
const pick = (r: Row) => useChecks.setPath("picked", r.spot.hash);

/** Beside the map: the checks the map around it shows on its level, then
 * those no map shows. */
export function MapList() {
  const state = usePanel((s) => s.state);
  const level = usePanel((s) => s.level);
  const rows = usePanel((s) => s.rows);
  const hidden = usePanel((s) => s.hidden);
  const here = useMemo(
    () => rowsOn(state, level, rows, hidden),
    [state, level, rows, hidden],
  );
  const off = useMemo(() => offMap(state, rows), [state, rows]);
  return <ListedChecks here={here} off={off} />;
}

/** Props for {@link ListedChecks}. */
interface ListedChecksProps {
  /** The checks the map shows now, the search kept. */
  here: Row[];
  /** The checks no map shows, the search kept. */
  off: Row[];
}

/** The checks the map shows now, then those no map shows, and the search,
 * kept with the window's view, that narrows them and the map. */
export function ListedChecks({ here, off }: ListedChecksProps) {
  const dev = usePanel((s) => s.dev.on);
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
        <Entry row={r} />
      </li>
    ));
  return (
    <section
      aria-label="Checks on the map"
      className="flex min-h-0 w-64 flex-col border-line border-l"
    >
      <div className="border-line border-b p-2">
        <Tip tip={dev && TAGS_TIP}>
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
        {dev && (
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

/** One check in the list. Memoized, and it reads its own pick, so a pick
 * or a search redraws only the entries it changes. */
const Entry = memo(function Entry({ row: r }: { row: Row }) {
  const hash = r.spot.hash;
  const picked = useChecks((s) => s.picked === hash);
  const { hoverRow } = usePanelStore().getState();
  return (
    <button
      type="button"
      aria-pressed={picked}
      data-pin={hash}
      onPointerEnter={() => hoverRow(r)}
      onPointerLeave={() => hoverRow(null)}
      onFocus={() => hoverRow(r)}
      onBlur={() => hoverRow(null)}
      className="flex w-full items-center gap-2 px-3 py-1 text-left hover:bg-hover aria-pressed:bg-hover"
      onClick={() => pick(r)}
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
  );
});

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
