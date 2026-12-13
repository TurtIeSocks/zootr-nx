import type { ReactNode } from "react";
import { Help } from "@/components/help";
import { noteClass } from "@/components/styles";
import type { HelpTopic } from "@/lib/help-topics";
import { cn } from "@/lib/utils";

/** Props for {@link PageHeader}. */
interface PageHeaderProps {
  title: string;
  /** A help bubble beside the title. */
  help?: HelpTopic;
  description?: ReactNode;
  actions?: ReactNode;
}

/** A page's title, its one-line description and actions at the trailing
 * edge. */
export function PageHeader({
  title,
  help,
  description,
  actions,
}: PageHeaderProps) {
  return (
    <header className="flex items-end justify-between gap-6 pt-2 pb-1">
      <div className="min-w-0">
        <div className="flex items-center gap-2">
          <h1 className="type-display text-ink">{title}</h1>
          {help && <Help topic={help} />}
        </div>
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
 * top: Checks, the Spoiler and the logs. The panel is `relative` so an
 * absolutely placed descendant (a `sr-only` label in a long list) is held
 * inside it, not at the window, whose own scrollbar it would add. */
export function PanelPage({ bar, barClassName, children }: PanelPageProps) {
  return (
    <Page wide className="min-h-0 flex-1">
      <section className="relative flex min-h-0 flex-1 flex-col overflow-hidden rounded-lg border border-line bg-surface shadow-xs">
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
