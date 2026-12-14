import { MapPin } from "lucide-react";
import type { PropsWithChildren, ReactNode } from "react";
import { SpotSplit } from "@/components/spot-split";
import { cn } from "@/lib/utils";
import { GroupHead } from "@/routes/dev/shared/cards";
import type { ActorView } from "@/routes/dev/sort";
import { useActorMapLabel } from "@/routes/dev/use-live-actors";
import { useDev } from "@/stores/dev";

/** Props for {@link ActorText}. */
interface ActorTextProps {
  actor: string;
  /** The check it is, said first with the actor after it, muted. */
  check?: string | null;
  /** What tells it from its actor's other placements. */
  tag?: string | null;
  /** Said at the row's end: how far away, or why it can't be used. */
  note?: string;
  /** Struck through, as a hidden actor is. */
  struck?: boolean;
}

/** A row's actor, tag and note, after its leading mark. */
export function ActorText({ actor, check, tag, note, struck }: ActorTextProps) {
  return (
    <>
      <span className={cn("truncate", struck && "line-through")}>
        {check ?? actor}
      </span>
      {check && (
        <span
          className={cn("truncate text-ink-faint", struck && "line-through")}
        >
          {actor}
        </span>
      )}
      {tag && (
        <span
          className={cn("truncate text-ink-faint", struck && "line-through")}
        >
          {tag}
        </span>
      )}
      {note && (
        <span className="ml-auto shrink-0 text-ink-faint tabular-nums">
          {note}
        </span>
      )}
    </>
  );
}

/** A faint line in a list, in place of its rows: loading, an error, no
 * match. */
export function ListNote({ children }: { children: ReactNode }) {
  return <li className="px-3 py-1 text-ink-faint text-xs">{children}</li>;
}

/** Props for {@link StarredRows} and {@link ShownRows}. */
interface RowsProps<R> {
  view: ActorView<R>;
  /** What the list holds, which names it. */
  what: "Actors" | "Live actors";
  /** A row's `<li>`, keyed. */
  children: (row: R) => ReactNode;
}

/** A list's starred rows under their own heading. Nothing with none, or
 * before the list is read. */
export function StarredRows<R>({ view, what, children: row }: RowsProps<R>) {
  if (view.status !== "ok" || view.rows.length === 0) return null;

  return (
    <>
      <GroupHead title="Starred" count={view.rows.length} />
      <ul aria-label={`Starred ${what.toLowerCase()}`}>{view.rows.map(row)}</ul>
    </>
  );
}

/** Props for {@link ShownRows}. */
interface ShownRowsProps<R> extends RowsProps<R> {
  /** Said while the first read is out. */
  reading: string;
  className?: string;
}

/** A list's rows, named for what they are and the map Link is on. Or a
 * note in their place: still reading, why it couldn't be read, or that
 * none match. */
export function ShownRows<R>({
  view,
  what,
  reading,
  className,
  children: row,
}: ShownRowsProps<R>) {
  const label = useActorMapLabel(what);

  return (
    <ul aria-label={label} className={className}>
      {view.status === "error" ? (
        <ListNote>{view.error}</ListNote>
      ) : view.status === "loading" ? (
        <ListNote>{reading}</ListNote>
      ) : view.rows.length === 0 ? (
        <ListNote>No actors match</ListNote>
      ) : (
        view.rows.map(row)
      )}
    </ul>
  );
}

/** Its children, once the game says which map Link is on. */
export function MapGate({ children }: PropsWithChildren) {
  const map = useDev((s) => s.game.state?.map);

  if (!map) {
    return <p className="text-ink-faint text-xs">Waiting for the map</p>;
  }

  return children;
}

/** The spot by an actor Link warps to. A row's click warps, so the lead
 * only shows the spot, and opens the menu. */
export function TeleportSpot() {
  return (
    <div className="flex items-center gap-2">
      <SpotSplit label={(spot) => `Side: ${spot}`} icon={MapPin} />
    </div>
  );
}
