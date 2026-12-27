import { memo, useId } from "react";
import type { LinkLine } from "@/bindings";
import { markKey, pairs } from "@/features/map-view/marks";
import { usePanelStore } from "@/features/map-view/panel-store";
import {
  type RoomsWhere,
  shapesOn,
} from "@/features/map-view/rooms/room-spots";
import { VIA_COLOR } from "@/features/map-view/rooms/via-color";
import {
  openPart,
  partName,
  roomOf,
  useOutlines,
  useRooms,
} from "@/features/map-view/rooms-data";
import { xz } from "@/lib/map/levels";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

/** The way a pair's arrow draws: a free one if any, else its first. */
const lead = (ways: LinkLine[]) =>
  ways.find((w) => w.line.needs === "always") ?? (ways[0] as LinkLine);

/** Whether link `l` is of yours: drawn, or reviewed since derive guessed
 * it. */
const isYours = ({ line }: LinkLine) => line.yours && !line.guess;

/** How far a link's ends stop short of its labels, in pin radii. */
const GAP = 1.6;

/** Each pair of parts a link joins drawn once, an arrow from one's label
 * to the other's, bowed to its right so a way back runs beside it. Its
 * colour is its way (walk, drop, climb…), a free one's where it has one,
 * dashed where every way needs something, its ways in its hover card. While a
 * part's card is open its own links stand out and the rest fade. A click
 * opens the card of the part it leads into, where its need is edited. The
 * Links layer draws those of yours, the Derived pieces layer the rest.
 * Memoized: the map redraws on every pan, which changes none of this. */
export const RoomLinks = memo(function RoomLinks({
  map,
  floor,
  frame,
  r,
}: RoomsWhere & { r: number }) {
  const picked = useChecks((s) => s.picked);
  const yours = useUi((s) => s.mapLinks);
  const derived = useUi((s) => s.mapDerived);

  const rooms = useRooms(map);
  const outlines = useOutlines(map);

  const marker = useId();
  const { enter, leave } = usePanelStore().getState();

  const links = (rooms.status === "ok" ? rooms.data.links : []).filter((l) =>
    isYours(l) ? yours : derived,
  );
  const shapes =
    outlines.status === "ok"
      ? shapesOn(outlines.data.shapes, floor, frame)
      : [];
  const at = new Map(shapes.map((s) => [`${s.room}:${s.part}`, s.label]));
  const focus = picked ? roomOf(picked) : null;
  const mine = (room: number, part: string) =>
    focus?.map === map && focus.room === room && focus.part === part;

  return (
    <g data-room-links>
      <defs>
        <marker
          id={marker}
          viewBox="0 0 10 10"
          refX={8}
          refY={5}
          markerWidth={4}
          markerHeight={4}
          orient="auto-start-reverse"
        >
          <path d="M0 0L10 5L0 10z" fill="context-stroke" />
        </marker>
      </defs>
      {pairs(links).map(([key, ways]) => {
        const l = lead(ways);
        const a = at.get(`${l.from_room}:${l.from}`);
        const b = at.get(`${l.to}:${l.to_part}`);
        if (!a || !b || a === b) return null;
        const [[ax, az], [bx, bz]] = [xz({ at: a }), xz({ at: b })];
        const long = Math.hypot(bx - ax, bz - az);
        const cut = Math.min((r * GAP) / long, 0.3);
        const [sx, sz] = [ax + (bx - ax) * cut, az + (bz - az) * cut];
        const [ex, ez] = [bx - (bx - ax) * cut, bz - (bz - az) * cut];
        const bow = 0.15;
        const cx = (sx + ex) / 2 - (ez - sz) * bow;
        const cz = (sz + ez) / 2 + (ex - sx) * bow;
        const d = `M${sx} ${sz}Q${cx} ${cz} ${ex} ${ez}`;
        const lit = mine(l.from_room, l.from) || mine(l.to, l.to_part);
        const to = { map, room: l.to, part: l.to_part };
        const pin = markKey({ kind: "link", map, id: key });
        return (
          // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
          <g
            key={key}
            data-ways={ways.length}
            data-pin={pin}
            role="button"
            tabIndex={-1}
            aria-label={`${l.line.what} from ${partName(l.from_room, l.from)} to ${partName(l.to, l.to_part)}`}
            opacity={focus && !lit ? 0.15 : lit ? 1 : 0.7}
            className="pointer-events-auto cursor-pointer"
            onClick={() => openPart(to)}
            // Not while a drag pans the map.
            onPointerEnter={(e) => !e.buttons && enter(pin)}
            onPointerLeave={leave}
          >
            <path
              d={d}
              fill="none"
              stroke="transparent"
              strokeWidth={r * 0.8}
            />
            <path
              data-via={l.via}
              d={d}
              fill="none"
              stroke={VIA_COLOR[l.via] ?? "var(--color-ink-muted)"}
              strokeWidth={r * (lit ? 0.32 : 0.2)}
              strokeLinecap="round"
              strokeDasharray={
                l.line.needs === "always" ? undefined : `${r * 0.6} ${r * 0.35}`
              }
              markerEnd={`url(#${CSS.escape(marker)})`}
            />
          </g>
        );
      })}
    </g>
  );
});
