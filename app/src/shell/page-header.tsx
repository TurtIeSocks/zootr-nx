import { ChevronRight, Globe } from "lucide-react";
import { Fragment, type ReactNode } from "react";
import { Help } from "@/components/help";
import { noteClass } from "@/components/styles";
import type { HelpTopic } from "@/help/topics";
import { useScope } from "@/lib/scope";
import { cn } from "@/lib/utils";
import { FindButton } from "@/shell/find/find-button";
import { useTrail } from "@/shell/trail";
import { go } from "@/stores/shell";

/** The content's drag band, as tall as the title bar: the breadcrumb, and
 * the search alone at the trailing edge. */
export function Topbar() {
  const trail = useTrail();
  return (
    <div
      data-tauri-drag-region
      className="flex h-(--titlebar) shrink-0 items-center gap-2 pr-3 pl-6"
    >
      <ol
        aria-label="Breadcrumb"
        data-tauri-drag-region
        className="mr-auto flex min-w-0 items-center gap-1.5 text-[13px] text-ink-faint"
      >
        {trail.map((c, i) => (
          <Fragment key={trail.slice(0, i + 1).join("/")}>
            {i > 0 && (
              <ChevronRight aria-hidden className="size-3.5 shrink-0" />
            )}
            <li
              aria-current={c.place ? undefined : "page"}
              data-tauri-drag-region
              className="flex min-w-0"
            >
              {c.place ? (
                <button
                  type="button"
                  onClick={() => c.place && go(c.place)}
                  className="-mx-1 cursor-pointer truncate rounded-xs px-1 py-0.5 transition-colors duration-(--duration-fast) ease-out hover:bg-surface-hover hover:text-ink"
                >
                  {c.label}
                </button>
              ) : (
                <span className="truncate font-medium text-ink">{c.label}</span>
              )}
            </li>
          </Fragment>
        ))}
      </ol>
      <FindButton />
    </div>
  );
}

/** Props for {@link PageHeader}. */
interface PageHeaderProps {
  title: string;
  /** A help bubble beside the title. */
  help?: HelpTopic;
  /** The page sets a draft, so outside a run it sets the defaults for new
   * playthroughs: marked with a globe and a line saying so. */
  defaults?: boolean;
  description?: ReactNode;
  actions?: ReactNode;
}

/** The line under a Global page's title. */
const GLOBAL_NOTE =
  "Defaults for new playthroughs. Runs you've made keep their own.";

/** A page's title, its one-line description and actions at the trailing
 * edge. */
export function PageHeader({
  title,
  help,
  defaults,
  description,
  actions,
}: PageHeaderProps) {
  const global = useScope() === "Global" && defaults;
  return (
    <header className="flex items-end justify-between gap-6 pt-2 pb-1">
      <div className="min-w-0">
        <div className="flex items-center gap-2">
          {global && <Globe aria-hidden className="size-5 text-ink-muted" />}
          <h1 className="type-display text-ink">{title}</h1>
          {help && <Help topic={help} />}
        </div>
        {global && <p className={cn(noteClass, "mt-1")}>{GLOBAL_NOTE}</p>}
        {description && (
          <p className={cn(noteClass, "mt-1 max-w-[60ch]")}>{description}</p>
        )}
      </div>
      {actions && <div className="flex shrink-0 gap-2">{actions}</div>}
    </header>
  );
}

/** Props for {@link Page}. */
interface PageProps {
  wide?: boolean;
  className?: string;
  children: ReactNode;
}

/** Props for {@link PanelPage}. */
interface PanelPageProps {
  /** The tools along the panel's top edge, over a rule. */
  bar?: ReactNode;
  /** Classes for that bar, such as a wider gap. */
  barClassName?: string;
  children: ReactNode;
}

/** A full-width page filled by one bordered panel, its tools along the
 * top: Checks, the Spoiler and the logs. */
export function PanelPage({ bar, barClassName, children }: PanelPageProps) {
  return (
    <Page wide className="min-h-0 flex-1">
      <section className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-lg border border-line bg-surface shadow-xs">
        {bar && (
          <div
            className={cn(
              "flex flex-wrap items-center gap-x-3 gap-y-2 border-line border-b px-3 py-2",
              barClassName,
            )}
          >
            {bar}
          </div>
        )}
        {children}
      </section>
    </Page>
  );
}

/** The centred page column. `wide` lets tables and logs run full width. */
export function Page({ wide, className, children }: PageProps) {
  return (
    <div
      className={cn(
        "mx-auto flex w-full flex-col gap-5",
        !wide && "max-w-(--content-width)",
        className,
      )}
    >
      {children}
    </div>
  );
}
