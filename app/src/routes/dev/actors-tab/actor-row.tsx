import { Eye, EyeOff } from "lucide-react";
import { memo } from "react";
import type { DevNear } from "@/bindings";
import { Tip } from "@/components/tip";
import { cn } from "@/lib/utils";
import { warpBeside } from "@/routes/dev/requests";
import { ActorText } from "@/routes/dev/shared/actors";
import { StarButton } from "@/routes/dev/shared/stars";
import { useStar } from "@/routes/dev/stars";
import { ROW, ROW_ACTION, ROW_BUTTON } from "@/routes/dev/styles";
import { hex } from "@/routes/dev/tag";
import type { ShownActor } from "@/routes/dev/use-actors";
import { named, toggle } from "@/routes/dev/use-live-actors";
import { send, useCanSend } from "@/stores/dev";

/** Props for {@link ActorRow}. */
interface ActorRowProps {
  row: ShownActor;
}

/** Whether two draws of a row read the same. Each read makes the rows
 * afresh, but keeps each placement and live actor that didn't change. */
const sameRow = ({ row: a }: ActorRowProps, { row: b }: ActorRowProps) =>
  a.placed === b.placed &&
  a.near === b.near &&
  a.tag === b.tag &&
  a.distance === b.distance;

/** A placement as three buttons: its eye hides or shows the live actor,
 * its name warps Link beside it on the side picked, and its star stars
 * it. Memoized, so a read that didn't change it skips its redraw. */
export const ActorRow = memo(function ActorRow({ row }: ActorRowProps) {
  const name = named(row.placed.actor, row.tag);

  return (
    <div className={cn(ROW, "pl-1")}>
      <EyeButton near={row.near} tag={row.tag} name={name} />
      <WarpButton row={row} name={name} />
      <RowStar hash={row.placed.hash} name={name} />
    </div>
  );
}, sameRow);

/** Hides the live actor's model or shows it again. Off while it isn't
 * loaded, or while the game keeps it hidden, which a show never undoes. */
function EyeButton({
  near,
  tag,
  name,
}: {
  near?: DevNear;
  tag: string | null;
  name: string;
}) {
  const can = useCanSend();

  const hidden = near?.hidden === "ours";
  const why = !near
    ? "Not loaded"
    : near.hidden === "game"
      ? "Hidden by game"
      : undefined;

  return (
    <Tip tip={why} wrap lazy>
      <button
        type="button"
        aria-label={`${hidden ? "Show" : "Hide"} ${name}`}
        aria-pressed={hidden}
        disabled={!can || !!why}
        onClick={() =>
          near &&
          send("hide", `${hidden ? "show" : "hide"} ${name}`, () =>
            toggle(near, tag),
          )
        }
        className={cn(ROW_ACTION, hidden ? "text-ink" : "text-ink-faint")}
      >
        {hidden || why ? <EyeOff /> : <Eye />}
      </button>
    </Tip>
  );
}

/** The name and distance: a click warps Link beside it. Its tip gives the
 * hash, as the logs print it and in decimal. */
function WarpButton({ row, name }: ActorRowProps & { name: string }) {
  const can = useCanSend();

  const { placed, tag, distance, near } = row;

  return (
    <Tip tip={`#${hex(placed.hash)} · ${placed.hash}`} lazy>
      <button
        type="button"
        aria-label={`Warp beside ${name}`}
        disabled={!can}
        onClick={() => void warpBeside(placed.actor, placed.hash)}
        className={cn(
          ROW_BUTTON,
          "pl-1",
          near?.hidden === "ours" && "text-ink-muted",
        )}
      >
        <ActorText
          actor={placed.actor}
          check={placed.check}
          tag={tag}
          note={distance === undefined ? undefined : `${distance.toFixed(1)} m`}
          struck={near?.hidden === "ours"}
        />
      </button>
    </Tip>
  );
}

/** The row's star, always shown. Subscribes to its key alone. */
function RowStar({ hash, name }: { hash: string; name: string }) {
  const { on, toggle: flip } = useStar("actors", hash);

  return <StarButton shown name={name} on={on} onToggle={flip} />;
}
