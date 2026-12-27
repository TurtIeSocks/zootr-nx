import { useEffect, useState } from "react";
import { commands, type GroundFloor, type MapShown } from "@/bindings";
import { GLASS } from "@/features/map-view/glass";
import { call } from "@/lib/api";
import { cn } from "@/lib/utils";
import { floorAt } from "./mesh";
import type { Stage } from "./stage";
import { spotOf } from "./steer";
import { tipLines } from "./tip-lines";

/** How long the tip stays before it follows the pointer on, in ms. */
const BEAT = 50;

/** Props for {@link GroundTip}. */
interface GroundTipProps {
  stage: Stage;
  area: string;
  /** The state it's in. */
  shown: MapShown;
  /** Its floors, in a dungeon. */
  floors: GroundFloor[];
  /** How deep Link floats, in m. */
  floats: number;
}

/** What the tip says, and where in the picture. */
interface Said {
  x: number;
  y: number;
  lines: string[];
}

/** Says what ground is under the pointer, and under that. */
export function GroundTip({
  stage,
  area,
  shown,
  floors,
  floats,
}: GroundTipProps) {
  const [said, setSaid] = useState<Said | null>(null);

  useEffect(() => {
    const { el, canvas } = stage;
    let at: PointerEvent | null = null;
    let busy = false;
    let live = true;
    // One question at a time, the newest place next.
    const ask = async () => {
      if (busy) return;
      busy = true;
      while (at && live) {
        const e: PointerEvent = at;
        at = null;
        const hit = stage.hit(spotOf(stage, e));
        const under = hit
          ? await call(
              commands.mapFloors(area, shown, [hit.at[0], hit.at[2]]),
            ).catch(() => [])
          : [];
        if (!live) return;
        const r = el.getBoundingClientRect();
        setSaid(
          hit && {
            x: e.clientX - r.left,
            y: e.clientY - r.top,
            lines: tipLines(
              hit,
              under,
              shown.child,
              floats,
              floorAt(floors, hit.at[1]),
            ),
          },
        );
        await new Promise((next) => setTimeout(next, BEAT));
      }
      busy = false;
    };
    const move = (e: PointerEvent) => {
      if (e.buttons) return;
      // A mark says what it is itself.
      if (e.target !== canvas) return gone();
      at = e;
      void ask();
    };
    const gone = () => {
      at = null;
      setSaid(null);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerleave", gone);
    const stop = stage.watch(gone);
    return () => {
      live = false;
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerleave", gone);
      stop();
      setSaid(null);
    };
  }, [stage, area, shown, floors, floats]);

  if (!said) return null;

  return (
    <div
      role="status"
      className={cn(
        GLASS,
        "pointer-events-none absolute z-10 rounded-md px-2 py-1 text-xs tabular-nums whitespace-nowrap",
      )}
      style={{ left: said.x + 14, top: said.y + 14 }}
    >
      {said.lines.map((line) => (
        <p key={line}>{line}</p>
      ))}
    </div>
  );
}
