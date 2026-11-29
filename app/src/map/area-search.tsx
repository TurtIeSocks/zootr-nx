import { Search } from "lucide-react";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import type { Area, MapState } from "@/bindings";
import { Marked } from "@/components/palette/marked";
import { hasAll, words } from "@/lib/matching";
import { cn } from "@/lib/utils";
import { GLASS } from "@/map/glass";
import { areaOf, isDungeon, type Level, levelFor } from "@/map/levels";

/** Props for {@link AreaSearch}. */
interface AreaSearchProps {
  state: MapState;
  level: Level;
  onLevel: (level: Level) => void;
}

/** A frosted pill over the map's top that names the level shown. Hover
 * widens it, and a click or focus searches the areas: ↑↓ move, ↵ opens,
 * esc leaves. */
export function AreaSearch({ state, level, onLevel }: AreaSearchProps) {
  const id = useId();
  const input = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState(false);
  const [at, setAt] = useState(0);
  const ws = words(query);
  const found = useMemo(
    () =>
      state.areas
        .filter((a) => a.frame && hasAll(a.label, words(query)))
        .sort((a, b) => a.label.localeCompare(b.label)),
    [state.areas, query],
  );
  useEffect(() => {
    // Optional: jsdom lacks it.
    document
      .getElementById(`${id}-${at}`)
      ?.scrollIntoView?.({ block: "nearest" });
  }, [id, at]);
  const go = (a: Area | undefined) => {
    if (!a) return;
    onLevel(levelFor(state, a, level.age));
    input.current?.blur();
  };
  const title = areaOf(state, level)?.label ?? "World map";
  const shown = open && found.length > 0;
  return (
    <div className="absolute top-2 left-1/2 z-10 -translate-x-1/2">
      <div
        className={cn(
          GLASS,
          "flex h-8 w-52 items-center gap-2 rounded-full px-3 opacity-85 transition-[width,opacity] duration-300 ease-out focus-within:w-80 focus-within:opacity-100 hover:w-80 hover:opacity-100",
        )}
      >
        <Search className="size-4 shrink-0 text-ink-muted" />
        <input
          ref={input}
          type="search"
          aria-label="Find an area"
          aria-controls={`${id}-list`}
          placeholder={open ? "Find an area" : title}
          value={query}
          onFocus={() => setOpen(true)}
          onBlur={() => {
            setOpen(false);
            setQuery("");
            setAt(0);
          }}
          onChange={(e) => {
            setQuery(e.target.value);
            setAt(0);
          }}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown")
              setAt((i) => Math.min(i + 1, found.length - 1));
            else if (e.key === "ArrowUp") setAt((i) => Math.max(i - 1, 0));
            else if (e.key === "Enter") go(found[at]);
            else if (e.key === "Escape") input.current?.blur();
            else return;
            e.preventDefault();
          }}
          className="min-w-0 flex-1 truncate bg-transparent font-medium text-ink text-sm outline-none placeholder:text-ink focus:placeholder:text-ink-muted"
        />
      </div>
      {shown && (
        // biome-ignore lint/a11y/useSemanticElements: a fieldset is for form controls, this groups the results
        <div
          id={`${id}-list`}
          role="group"
          aria-label="Areas"
          className={cn(
            GLASS,
            "absolute top-10 left-1/2 flex max-h-72 w-80 -translate-x-1/2 flex-col overflow-auto rounded-lg p-1",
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
              onClick={() => go(a)}
              className="flex cursor-pointer items-center justify-between gap-2 rounded-md px-2 py-1 text-left text-ink-muted text-sm aria-current:bg-hover aria-current:text-ink"
            >
              <Marked text={a.label} words={ws} />
              {isDungeon(a) && (
                <span className="shrink-0 text-xs">Dungeon</span>
              )}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
