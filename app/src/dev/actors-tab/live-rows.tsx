import { Eye, EyeOff, Navigation } from "lucide-react";
import { memo } from "react";
import type { DevNear } from "@/bindings";
import { Tip } from "@/components/tip";
import { warpBeside } from "@/dev/requests";
import { ActorText, ListNote } from "@/dev/shared/actors";
import { StarRow } from "@/dev/shared/stars";
import { useStar } from "@/dev/stars";
import { HOVER_ACTION, ROW } from "@/dev/styles";
import { type LiveRow, named, toggle } from "@/dev/use-live-actors";
import { cn } from "@/lib/utils";
import { send, useCanSend } from "@/stores/dev";

export function LiveRows({ rows, map }: { rows: LiveRow[]; map: string }) {
  if (rows.length === 0) return <ListNote>No actors match</ListNote>;

  return rows.map((row) => (
    <li key={row.near.hash}>
      {row.near.hidden === "game" ? (
        <GameHidden row={row} />
      ) : (
        <LiveActor row={row} map={map} />
      )}
    </li>
  ));
}

/** A live row's name, tag and distance, after its leading mark. */
function RowText({
  row: { near, tag },
  note,
  struck,
}: {
  row: LiveRow;
  note?: string;
  struck?: boolean;
}) {
  return (
    <ActorText
      actor={near.actor}
      check={near.check}
      tag={tag}
      note={note ?? `${near.distance?.toFixed(1) ?? "?"} m`}
      struck={struck}
    />
  );
}

/** Props for {@link LiveActor}. */
interface LiveActorProps {
  row: LiveRow;
  map: string;
}

/** Whether two draws of a live actor read the same. Each read makes its
 * rows afresh, but keeps each actor that didn't change. */
const sameActor = (a: LiveActorProps, b: LiveActorProps) =>
  a.row.near === b.row.near && a.row.tag === b.row.tag && a.map === b.map;

/** A live actor: a click hides its model or shows it again, and Warp
 * beside, on hover, takes Link to it on the side picked in Warp. Memoized,
 * so a read that didn't change it skips its redraw. */
const LiveActor = memo(function LiveActor({ row, map }: LiveActorProps) {
  const hidden = row.near.hidden === "ours";
  const { actor, hash } = row.near;
  const name = named(actor, row.tag);
  const star = useStar("actors", hash);

  return (
    <StarRow
      star={{ name, on: star.on, onToggle: star.toggle }}
      aria-pressed={hidden}
      onClick={() =>
        send("hide", `${hidden ? "show" : "hide"} ${name}`, () =>
          toggle(row.near, map, row.tag),
        )
      }
      className={cn(hidden && "text-ink-muted")}
      actions={<WarpButton name={name} {...row.near} />}
    >
      {hidden ? <EyeOff aria-hidden /> : <Eye aria-hidden />}
      <RowText row={row} struck={hidden} />
    </StarRow>
  );
}, sameActor);

interface WarpButtonProps extends Pick<DevNear, "actor" | "hash"> {
  name: string;
}

function WarpButton({ actor, hash, name }: WarpButtonProps) {
  const can = useCanSend();

  return (
    <Tip tip="Warp beside">
      <button
        type="button"
        aria-label={`Warp beside ${name}`}
        disabled={!can}
        onClick={() => void warpBeside(actor, hash)}
        className={cn(HOVER_ACTION, "text-ink-muted")}
      >
        <Navigation />
      </button>
    </Tip>
  );
}

/** An actor the game keeps hidden: shown, not toggled, since a show never
 * undoes the game's own hide. */
function GameHidden({ row }: { row: LiveRow }) {
  return (
    <div className={cn(ROW, "py-1 pl-3 text-ink-faint")}>
      <EyeOff aria-hidden className="mr-1 opacity-50" />
      <RowText row={row} note="hidden by game" />
    </div>
  );
}
