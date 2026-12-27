import { useEffect, useRef, useState } from "react";
import type { Area } from "@/bindings";
import { GLASS } from "@/features/map-view/glass";
import type { MapSvgProps } from "@/features/map-view/map-svg";
import { useMapShown } from "@/features/map-view/use-map-shown";
import type { Box } from "@/lib/map/levels";
import { useLoad } from "@/lib/use-load";
import { cn } from "@/lib/utils";
import { Compass } from "./compass";
import { GameTurns } from "./game-turns";
import { GroundTip } from "./ground-tip";
import { groundKey, loadGround } from "./load";
import { Look } from "./look";
import { OverGround } from "./over-ground";
import { openStage, type Stage } from "./stage";
import { Steering } from "./steering";
import { TurnButton } from "./turn-button";

/** Props for {@link Ground}. */
interface GroundProps extends Omit<MapSvgProps, "area" | "frame"> {
  area: Area;
  frame: Box;
}

/** `area` in 3D, in place of its flat picture (map in 3D spec, 1 and 2): drag
 * to move over the ground, right-drag to turn, wheel to zoom to the
 * pointer, double-click to see it whole. A click on nothing closes dev
 * mode's card. */
export function Ground(props: GroundProps) {
  const box = useRef<HTMLDivElement>(null);
  const shown = useMapShown(props.state, props.level);

  const [stage, setStage] = useState<Stage | null>(null);
  /** The ground drawn, by its key: a new one each time it's drawn. */
  const [drawn, setDrawn] = useState<{ key: string } | null>(null);

  const key = groundKey(props.state, props.area.name, shown);

  const loaded = useLoad(loadGround, key, true);

  const { area, frame } = props;
  const ground = loaded.status === "ok" ? loaded.data : null;
  // An area's other age stays up while this one loads. Another area doesn't.
  const mine = ground?.key.slice(1) === area.name ? ground : null;
  const at = drawn?.key.slice(1) === area.name ? mine : null;

  useEffect(() => {
    if (!box.current) return;
    const opened = openStage(box.current);
    setStage(opened);
    return () => {
      opened.close();
      setStage(null);
      setDrawn(null);
    };
  }, []);

  useEffect(() => {
    if (!mine) stage?.clear();
  }, [stage, mine]);

  useEffect(() => {
    if (!stage || mine?.key !== key) return;
    stage.show(area.name, mine, frame);
    setDrawn({ key: mine.key });
  }, [stage, mine, key, area.name, frame]);

  return (
    <div
      role="img"
      aria-label={`Map of ${area.label} in 3D`}
      className="absolute inset-0"
    >
      <div
        ref={box}
        className="absolute inset-0 cursor-grab touch-none select-none active:cursor-grabbing"
      >
        {stage && at && drawn?.key === key && (
          <OverGround
            {...props}
            stage={stage}
            shown={shown}
            floors={at.head.floors}
          />
        )}
      </div>
      {stage && at && drawn && (
        <Look
          state={props.state}
          level={props.level}
          area={area}
          frame={frame}
          stage={stage}
          drawn={drawn}
          ground={key}
          floors={at.head.floors}
        />
      )}
      {stage && <Steering {...props} stage={stage} />}
      {stage && <GameTurns stage={stage} />}
      {stage && <Compass stage={stage} onMove={props.onMove} />}
      <TurnButton />
      {stage && at && (
        <GroundTip
          stage={stage}
          area={area.name}
          shown={shown}
          floors={at.head.floors}
          floats={at.head.float ?? 0}
        />
      )}
      {!at && (
        <p
          className={cn(
            GLASS,
            "absolute top-1/2 left-1/2 -translate-x-1/2 rounded-full px-3 py-1 text-ink-muted text-xs",
          )}
        >
          {loaded.status === "error"
            ? `Couldn't read the ground: ${loaded.error}`
            : "Reading the ground…"}
        </p>
      )}
    </div>
  );
}
