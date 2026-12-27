import type { Area, EntrySpot, MapState } from "@/bindings";
import type { Lit } from "@/features/map-view/lit";
import { usePanel } from "@/features/map-view/panel-store";
import { Patch } from "@/features/map-view/patch";
import { Placed } from "@/features/map-view/placed";
import { type RoomsWhere, roomsWhere } from "@/features/map-view/rooms";
import { useOutlines } from "@/features/map-view/rooms-data";
import { placeIn, useSpread } from "@/features/map-view/use-spread";
import { near } from "@/features/map-view/view-3d";
import type { Point } from "@/lib/map/levels";
import { type Box, type Level, pinsOn, xyz, xz } from "@/lib/map/levels";

/** Props for {@link RowLight}. */
interface RowLightProps {
  state: MapState;
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  frame: Box;
  r: number;
}

/** What the row of the card under the pointer names, lit on the map
 * whichever layers are on (map debug tools spec, 4): a part's floor, or a
 * ring round a check, a switch or an exit. Nothing for one on another
 * floor. Subscribes to what's lit. */
export function RowLight({ state, area, level, frame, r }: RowLightProps) {
  const lit = usePanel((s) => s.lit);

  const where = roomsWhere(area, level, frame);

  if (!lit || !where) return null;

  const [kind, ...id] = lit.split(":");

  return (
    <g data-lit={lit} className="pointer-events-none">
      {kind === "check" ? (
        <LitCheck state={state} level={level} hash={id.join(":")} r={r} />
      ) : (
        <LitPlace where={where} lit={lit} r={r} />
      )}
    </g>
  );
}

/** Props for {@link LitCheck}. */
interface LitCheckProps {
  state: MapState;
  level: Level;
  hash: string;
  r: number;
}

/** A ring round a check, where its pin draws. */
function LitCheck({ state, level, hash, r }: LitCheckProps) {
  const spread = useSpread();

  const pin = pinsOn(state, level).find(
    (p) => p.hash === hash || p.also?.includes(hash),
  );

  if (!pin) return null;

  return <Ring at={placeIn(spread, pin.hash, pin)} r={r} />;
}

/** Props for {@link LitPlace}. */
interface LitPlaceProps {
  where: RoomsWhere;
  lit: Lit;
  r: number;
}

/** A part's floor, or a ring round each spot of a switch or an exit.
 * Subscribes to the map's outlines. */
function LitPlace({ where, lit, r }: LitPlaceProps) {
  const outlines = useOutlines(where.map);

  if (outlines.status !== "ok") return null;

  const { shapes, switches, exits } = outlines.data;
  const here = <T extends { floor: string | null }>(all: T[]) =>
    all.filter((s) => s.floor === where.floor);
  const rings = (kind: "switch" | "exit", spots: EntrySpot[]) =>
    here(spots)
      .filter((s) => `${kind}:${s.hash}` === lit)
      .map((s) => {
        const [x, z] = xz(s);
        return <Ring key={`${kind}:${x}:${z}`} at={xyz(s)} r={r} />;
      });

  return (
    <>
      {here(shapes)
        .filter((s) => `part:${s.room}:${s.part}` === lit)
        .map((s) => (
          <Patch
            key={s.part}
            rings={s.rings}
            on={near(s.label[1])}
            color="var(--color-focus)"
            fillOpacity={0.35}
            strokeWidth={r * 0.25}
          />
        ))}
      {rings("switch", switches)}
      {rings("exit", exits)}
    </>
  );
}

/** Props for {@link Ring}. */
interface RingProps {
  at: Point;
  r: number;
}

/** The ring round a spot. */
function Ring({ at, r }: RingProps) {
  return (
    <Placed at={at}>
      <circle
        r={r * 1.8}
        fill="var(--color-focus)"
        fillOpacity={0.35}
        stroke="var(--color-focus)"
        strokeWidth={r * 0.3}
      />
    </Placed>
  );
}
