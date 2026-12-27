import { isOwn } from "@/features/map-view/link-arrows";
import { moveEnd, saveEnds } from "@/features/map-view/link-place";
import { usePanelStore } from "@/features/map-view/panel-store";
import { Placed } from "@/features/map-view/placed";
import {
  type RoomsWhere,
  type ShownArrow,
  useArrows,
  useRun,
} from "@/features/map-view/rooms";
import type { RoomAt } from "@/features/map-view/rooms-data";
import { useDrag } from "@/features/map-view/use-drag";
import { near, useStood } from "@/features/map-view/view-3d";
import type { Ends } from "@/lib/map/arrows";

/** Props for {@link LinkEnds}. */
interface LinkEndsProps {
  where: RoomsWhere;
  /** The part whose card is open. */
  at: RoomAt | null;
  /** They're of every arrow, not only that part's. */
  all: boolean;
  r: number;
}

/** A handle on each end of the arrows of a part's links, or of every one:
 * those with an arrow of their own, between hand-owned places. */
export function LinkEnds({ where, at, all, r }: LinkEndsProps) {
  const arrows = useArrows(where);

  return arrows
    .filter(
      ({ from, to, ways }) =>
        ways.every(isOwn) &&
        from.drawn &&
        to.drawn &&
        (all ||
          (at && [from, to].some((s) => s.map === at.map && samePart(s, at)))),
    )
    .flatMap((arrow) =>
      ([0, 1] as const).map((i) => (
        <EndHandle key={`${arrow.key} ${i}`} arrow={arrow} i={i} r={r} />
      )),
    );
}

/** Whether `a` and `b` are the same part of a map. */
const samePart = (a: RoomAt, b: RoomAt) =>
  a.room === b.room && a.part === b.part;

/** Props for {@link EndHandle}. */
interface EndHandleProps {
  arrow: ShownArrow;
  /** Which end: where it starts, or stops. */
  i: 0 | 1;
  r: number;
}

/** A ring round an arrow's end, on its zone's floor. Subscribes to where the
 * arrow runs. */
function EndHandle({ arrow, i, r }: EndHandleProps) {
  const { ends } = useRun(arrow, r);

  const side = i === 0 ? arrow.from : arrow.to;

  const [x, z] = ends[i];

  const high = useStood([x, z], near(side.y));

  return (
    <Placed at={[x, high, z]}>
      <EndGrip arrow={arrow} i={i} r={r} ends={ends} high={high} />
    </Placed>
  );
}

/** The ring itself, to drag. The map takes none of it for a pan, a click or
 * a double-click. */
function EndGrip({
  arrow,
  i,
  r,
  ends,
  high,
}: EndHandleProps & { ends: Ends; high: number }) {
  const panel = usePanelStore();
  const { handlers } = useDrag({
    move: (_, p) => moveEnd(arrow, ends, i, p),
    drop: () => void saveEnds(panel, arrow),
    high,
    level: true,
  });

  const { from, to } = arrow;

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: a handle for the pointer
    <circle
      data-link-end={`${arrow.key} ${i}`}
      r={r * 0.55}
      fill="var(--color-surface)"
      fillOpacity={0.25}
      stroke="var(--color-ink)"
      strokeWidth={r * 0.12}
      className="pointer-events-auto cursor-move"
      onClick={(e) => e.stopPropagation()}
      onDoubleClick={(e) => e.stopPropagation()}
      {...handlers}
    >
      <title>{`Arrow from ${from.name} to ${to.name}: drag this end`}</title>
    </circle>
  );
}
