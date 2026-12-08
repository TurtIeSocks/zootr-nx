import {
  ChevronRight,
  FlaskConical,
  type LucideIcon,
  Package,
  Pin,
} from "lucide-react";
import { type ReactNode, useState } from "react";
import { Tip } from "@/components/tip";
import { ChangedDot } from "@/components/ui/badge";
import type { Settings } from "@/lib/config";
import { hasAll, words } from "@/lib/matching";
import {
  allChips,
  chipText,
  type MarkedChip,
  markedChips,
} from "@/lib/settings";
import { cn } from "@/lib/utils";
import { groupIcon, type Section, shows } from "@/shell/nav";
import { useConfig, useDevTools } from "@/stores/config";
import { openSettings } from "@/stores/shell";

/** A tile shows this many chips, then "+N more". */
const SHOWN = 6;

/** An extra that's on: its tile's count and chips. */
export interface ExtraView {
  meta: string;
  chips: string[];
}

/** Props for {@link Tiles}. */
interface TilesProps {
  settings: Settings;
  /** What the chips are marked against, or null for no marks. */
  base: Settings | null;
  plando: ExtraView | null;
  /** The mods' tile, for a view that shows them. */
  mods?: ExtraView;
  test: ExtraView | null;
  /** The tiles open in place and link nowhere: a started run's, whose
   * settings can't change. */
  expanded?: boolean;
  /** An expanded view lists the settings at their defaults too. */
  defaults?: boolean;
  /** An expanded view lists only the settings it matches. */
  query?: string;
}

/** One tile to draw: a group's or an extra's. */
interface TileView {
  key: string;
  icon: LucideIcon;
  name: string;
  meta?: string;
  /** Where a click goes, for a linking tile. */
  section?: Section;
  off?: boolean;
  chips: MarkedChip[];
  /** What it says with no chips. */
  empty?: string;
}

/** The chips of an extra, as a tile lists them. */
const extraChips = (view: ExtraView): MarkedChip[] =>
  view.chips.map((label) => ({ id: label, label }));

/** A tile per settings group, in schema order, then the extras. */
export function Tiles({
  settings,
  base,
  plando,
  mods,
  test,
  expanded = false,
  defaults = false,
  query = "",
}: TilesProps) {
  const [schema] = useConfig.usePath("schema");
  const [groups] = useConfig.usePath("groups");
  const devTools = useDevTools();
  const [open, setOpen] = useState<string[]>([]);
  const ws = words(query);
  const searching = ws.length > 0;
  const keep = (name: string, chips: MarkedChip[]) =>
    searching
      ? chips.filter((c) => hasAll(`${name} ${chipText(c)}`, ws))
      : chips;
  const tiles: TileView[] = groups.map(({ name }) => {
    const defs = schema.filter(
      (d) => d.group === name && (devTools || !d.experimental),
    );
    const chips =
      expanded && defaults
        ? allChips(defs, schema, settings, base)
        : markedChips(defs, schema, settings, base);
    const on = chips.filter((c) => !c.quiet && c.mark !== "gone").length;
    return {
      key: name,
      icon: groupIcon(name),
      name,
      meta: on > 0 ? `${on} on` : undefined,
      section: name,
      chips: keep(name, chips),
      empty: "Defaults",
    };
  });
  // A build that carried a test setup shows it with the tools off too.
  const extras: TileView[] = [
    { name: "Plando", section: "plando", icon: Pin, view: plando },
    ...(mods ? [{ name: "Mods", icon: Package, view: mods }] : []),
    { name: "Test Setup", section: "test", icon: FlaskConical, view: test },
  ]
    .filter((e) => e.view || !e.section || shows(e.section, devTools))
    .map(({ name, section, icon, view }) => ({
      key: name,
      icon,
      name,
      meta: view?.meta ?? "Off",
      section,
      off: !view,
      chips: keep(name, view ? extraChips(view) : []),
    }));
  const drawn = (list: TileView[]) =>
    list
      .filter((t) => !searching || t.chips.length > 0)
      .map((t) => (
        <Tile
          key={t.key}
          view={t}
          expanded={expanded ? searching || open.includes(t.key) : undefined}
          onToggle={() =>
            setOpen((o) =>
              o.includes(t.key) ? o.filter((k) => k !== t.key) : [...o, t.key],
            )
          }
        />
      ));
  return (
    <div className="grid grid-cols-3 gap-2">
      {drawn(tiles)}
      <p className="type-overline col-span-full mt-2">Extras</p>
      {drawn(extras)}
    </div>
  );
}

/** Props for {@link Tile}. */
interface TileProps {
  view: TileView;
  /** Whether it's open, for a tile that opens in place. Unset, a click
   * opens its page, if it has one. */
  expanded?: boolean;
  onToggle: () => void;
}

/** A group or extra at a glance. A click opens its page, or opens the tile
 * to list every chip. */
function Tile({ view, expanded, onToggle }: TileProps) {
  const { icon: Icon, name, meta, section, off, chips, empty } = view;
  const links = expanded === undefined && section !== undefined;
  const inPlace = expanded !== undefined;
  return (
    <button
      type="button"
      aria-expanded={inPlace ? expanded : undefined}
      onClick={links ? () => openSettings(section) : onToggle}
      disabled={!links && !inPlace}
      className={cn(
        "group flex min-h-[92px] min-w-0 flex-col gap-2 rounded-md border border-line bg-surface p-3 text-left outline-none transition-colors duration-(--duration-fast) ease-out focus-visible:border-focus focus-visible:shadow-[0_0_0_1px_var(--focus)]",
        (links || inPlace) &&
          "cursor-pointer hover:border-line-strong hover:bg-surface-hover",
        expanded && "col-span-full",
      )}
    >
      <span
        className={cn(
          "flex w-full items-center gap-2 font-semibold text-[13px] text-ink",
          off && "font-medium text-ink-muted",
        )}
      >
        <Icon className="size-[15px] shrink-0 text-ink-muted" />
        {name}
        {meta && (
          <span className="ml-auto font-[450] text-[12px] text-ink-faint tabular-nums">
            {meta}
          </span>
        )}
        {(links || inPlace) && (
          <ChevronRight
            aria-hidden
            className={cn(
              "-ml-1 size-3.5 shrink-0 text-ink-faint transition-[opacity,transform] duration-(--duration-fast)",
              inPlace
                ? "opacity-100"
                : "opacity-0 group-hover:opacity-100 group-focus-visible:opacity-100",
              expanded && "rotate-90",
              !meta && "ml-auto",
            )}
          />
        )}
      </span>
      {chips.length > 0 ? (
        <Chips chips={chips} all={!!expanded} />
      ) : (
        empty && <Empty>{empty}</Empty>
      )}
    </button>
  );
}

/** Quiet words in a tile with no chips. */
function Empty({ children }: { children: ReactNode }) {
  return <span className="text-[12.5px] text-ink-faint">{children}</span>;
}

/** Props for {@link Chips}. */
interface ChipsProps {
  chips: MarkedChip[];
  /** Lists every chip, with no "+N more". */
  all: boolean;
}

/** A tile's first chips, then how many more. */
function Chips({ chips, all }: ChipsProps) {
  const more = all ? 0 : chips.length - SHOWN;
  return (
    <span className="flex flex-wrap gap-1">
      {(all ? chips : chips.slice(0, SHOWN)).map((c) => (
        <ChipView key={c.id} chip={c} />
      ))}
      {more > 0 && (
        <span className="inline-flex h-[22px] items-center px-1 text-[12px] text-ink-faint">
          +{more} more
        </span>
      )}
    </span>
  );
}

/** A chip: gold with a dot when new, outlined and struck through when
 * gone, quiet at its default. A changed choice says on hover what it was. */
function ChipView({ chip }: { chip: MarkedChip }) {
  const { label, value, mark, was, quiet } = chip;
  return (
    <Tip focusable tip={was !== undefined && `Was ${was}`}>
      <span
        data-mark={mark}
        className={cn(
          "inline-flex min-h-[22px] max-w-full items-center gap-[5px] rounded-sm bg-surface-sunken px-2 py-[5px] text-[12px] text-ink leading-[14px]",
          quiet && "text-ink-faint",
          mark === "new" && "bg-gold-soft text-gold-ink",
          mark === "gone" &&
            "bg-transparent text-ink-faint line-through decoration-ink-faint shadow-[inset_0_0_0_1px_var(--line-strong)]",
        )}
      >
        {mark === "new" && <ChangedDot className="size-[5px] shrink-0" />}
        <span>
          {label}
          {value !== undefined && ":"}
        </span>
        {value !== undefined && (
          <b
            className={cn(
              "font-medium",
              mark === "new" ? "text-gold-ink" : "text-ink-muted",
            )}
          >
            {value}
          </b>
        )}
        {mark && <span className="sr-only"> ({mark})</span>}
      </span>
    </Tip>
  );
}
