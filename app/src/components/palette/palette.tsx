import { Search, X } from "lucide-react";
import { memo, useCallback, useMemo, useState } from "react";
import { words as wordsOf } from "@/lib/matching";
import { cn } from "@/lib/utils";
import { Group } from "./group";
import { Keys } from "./keys";
import type {
  PaletteGroup,
  PaletteItem,
  PaletteKey,
  Shown,
} from "./palette.types";

/** The footer, drawn when its keys change and not with each keystroke in
 * the field. */
const Footer = memo(Keys);

const NO_KEYS: PaletteKey[] = [];

/** Props for {@link Palette}. */
export interface PaletteProps<T extends PaletteItem> {
  /** Names the dialog and its field. */
  label: string;
  placeholder: string;
  query: string;
  onQuery: (query: string) => void;
  /** The groups, in the order they list. */
  groups: PaletteGroup[];
  /** The results, in each group's order. */
  items: T[];
  /** The most each group shows while others show too. Past it, a line
   * counts the rest. */
  cap?: number;
  /** The one group shown, as a chip before the field. */
  scope?: PaletteGroup;
  /** Sets or clears the scope. Given, a group's "+N more" scopes to it. */
  onScope?: (group: PaletteGroup | undefined) => void;
  /** Said with nothing typed and nothing to show. */
  hint: string;
  onRun: (item: T) => void;
  onClose: () => void;
  /** A key beyond ↑↓, ↵ and esc. True when it took the key. */
  onKey?: (key: string, item: T | undefined) => boolean;
  /** The footer's extra keys, before esc. */
  keys?: PaletteKey[];
  /** What ↵ does, in the footer. */
  runLabel?: string;
  /** Places the scrim: absolute in a panel, fixed over a window. */
  className?: string;
  panelClassName?: string;
}

/** Each group with items, capped while more than one has any. */
function shownBy<T extends PaletteItem>(
  groups: PaletteGroup[],
  items: T[],
  cap: number,
): Shown<T>[] {
  const all = groups
    .map((group) => ({ group, all: items.filter((i) => i.group === group.id) }))
    .filter((g) => g.all.length > 0);
  const most = all.length > 1 ? cap : Number.POSITIVE_INFINITY;
  return all.map(({ group, all }) => ({
    group,
    items: all.slice(0, most),
    more: all.length - most,
  }));
}

/** A search over grouped results: ↑↓ move, ↵ runs the highlighted one,
 * esc or a click on the scrim closes. Each window fills it with its own
 * results. */
export function Palette<T extends PaletteItem>({
  label,
  placeholder,
  query,
  onQuery,
  groups,
  items,
  cap = Number.POSITIVE_INFINITY,
  scope,
  onScope,
  hint,
  onRun,
  onClose,
  onKey,
  keys = NO_KEYS,
  runLabel = "run",
  className,
  panelClassName,
}: PaletteProps<T>) {
  // The highlight starts again with each query or scope.
  const key = `${scope?.id ?? ""}\n${query}`;

  // By id, so a hover's handler holds still while the results change under
  // it, and the highlight follows its item.
  // biome-ignore lint/plugin/subscriptionLands: the input's keys and the hovered group both move the highlight and read it
  const [sel, setSel] = useState<{ key: string; id?: string }>({ key });

  const shown = shownBy(
    scope ? [scope] : groups,
    scope ? items.filter((i) => i.group === scope.id) : items,
    cap,
  );
  const flat = shown.flatMap((s) => s.items);
  /** Where `id` is among the results, or the top when it's gone. */
  const indexOf = (id?: string) =>
    Math.max(
      0,
      flat.findIndex((i) => i.id === id),
    );
  const at = sel.key === key ? indexOf(sel.id) : 0;
  // From the latest highlight, so presses faster than a render all count.
  const step = (by: number) =>
    setSel((s) => {
      const from = s.key === key ? indexOf(s.id) : 0;
      const to = Math.max(0, Math.min(from + by, flat.length - 1));
      return { key, id: flat[to]?.id };
    });
  const hit = flat[at];
  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown") step(1);
    else if (e.key === "ArrowUp") step(-1);
    else if (e.key === "Enter") hit && onRun(hit);
    else if (e.key === "Escape") onClose();
    else if (e.key === "Backspace" && scope && !query) onScope?.(undefined);
    else if (!onKey?.(e.key, hit)) return;
    e.preventDefault();
  };

  const hover = useCallback((item: T) => setSel({ key, id: item.id }), [key]);

  const words = useMemo(() => wordsOf(query), [query]);

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the scrim closes on a click; Esc closes from the keyboard
    <div
      className={cn("z-50 bg-scrim", className)}
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <div
        role="dialog"
        aria-modal
        aria-label={label}
        className={cn(
          "overflow-hidden rounded-xl bg-surface-raised shadow-lg",
          panelClassName,
        )}
      >
        <div className="flex items-center gap-2 border-line border-b px-3">
          <Search aria-hidden className="size-4 text-ink-faint" />
          {scope && (
            <span className="flex shrink-0 items-center gap-0.5 rounded bg-primary-soft py-0.5 pr-0.5 pl-1.5 text-[12px] text-primary-ink">
              <span data-scope>{scope.title}</span>
              <button
                type="button"
                aria-label="Search everything"
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => onScope?.(undefined)}
                className="cursor-pointer rounded p-0.5 hover:bg-surface-hover"
              >
                <X aria-hidden className="size-3" />
              </button>
            </span>
          )}
          <input
            // biome-ignore lint/a11y/noAutofocus: the palette opens to type in
            autoFocus
            aria-label={label}
            placeholder={placeholder}
            className="h-11 min-w-0 flex-1 bg-transparent text-[14px] outline-none"
            value={query}
            onChange={(e) => onQuery(e.target.value)}
            onKeyDown={onKeyDown}
          />
        </div>
        {flat.length === 0 ? (
          <p className="px-3 py-3 text-[13px] text-ink-faint">
            {query.trim() ? "No matches" : hint}
          </p>
        ) : (
          <div className="max-h-[60vh] overflow-auto py-1">
            {shown.map((s) => (
              <Group
                key={s.group.id}
                shown={s}
                words={words}
                active={hit}
                onHover={hover}
                onRun={onRun}
                onMore={onScope && (() => onScope(s.group))}
              />
            ))}
          </div>
        )}
        <Footer keys={keys} runLabel={runLabel} />
      </div>
    </div>
  );
}
