import { Search } from "lucide-react";
import { useState } from "react";
import type { Row } from "@/bindings";
import { nameOf } from "@/checks/rows";
import { statusClass } from "@/checks/status-looks";
import { Input } from "@/components/ui/input";
import { cn } from "@/lib/utils";
import { statusOf } from "@/map/levels";

/** Props for {@link MapList}. */
interface MapListProps {
  /** The checks the map shows now. */
  here: Row[];
  /** The checks no map shows. */
  off: Row[];
  picked: string | null;
  onPick: (row: Row) => void;
  /** The pointer or focus came onto an entry, or left it. */
  onHover: (row: Row | null) => void;
}

/** Beside the map: the checks it shows now, then those no map shows,
 * both narrowed by a search. */
export function MapList({ here, off, picked, onPick, onHover }: MapListProps) {
  const [query, setQuery] = useState("");
  const q = query.trim().toLowerCase();
  const found = (rows: Row[]) =>
    q ? rows.filter((r) => nameOf(r).toLowerCase().includes(q)) : rows;
  const entries = (rows: Row[]) =>
    found(rows).map((r) => (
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
            )}
          />
          <span className="truncate">{nameOf(r)}</span>
        </button>
      </li>
    ));
  return (
    <section
      aria-label="Checks on the map"
      className="flex min-h-0 w-64 flex-col border-line border-l"
    >
      <div className="relative border-line border-b p-2">
        <Search className="-translate-y-1/2 pointer-events-none absolute top-1/2 left-4 size-3.5 text-ink-faint" />
        <Input
          aria-label="Filter checks"
          placeholder={`${here.length} check${here.length === 1 ? "" : "s"} here`}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => e.key === "Escape" && setQuery("")}
          className="h-8 pl-7 text-[13px]"
        />
      </div>
      <div className="min-h-0 flex-1 overflow-auto text-[13px]">
        <ul aria-label="Here">{entries(here)}</ul>
        {off.length > 0 && (
          <details className="border-line border-t" open={!!q}>
            <summary className="cursor-pointer px-3 py-2 text-ink-muted text-xs">
              Not on the map ({found(off).length})
            </summary>
            <ul aria-label="Not on the map">{entries(off)}</ul>
          </details>
        )}
      </div>
    </section>
  );
}
