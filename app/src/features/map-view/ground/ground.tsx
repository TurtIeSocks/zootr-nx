import { useEffect, useRef, useState } from "react";
import type { Area } from "@/bindings";
import { GLASS } from "@/features/map-view/glass";
import type { MapSvgProps } from "@/features/map-view/map-svg";
import { useAllFloors } from "@/features/map-view/shown-levels";
import { useMapShown } from "@/features/map-view/use-map-shown";
import type { Box } from "@/lib/map/levels";
import { useLoad } from "@/lib/use-load";
import { cn } from "@/lib/utils";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";
import { dropArt, loadArt } from "./art";
import { Compass } from "./compass";
import { GroundTip } from "./ground-tip";
import { groundKey, loadGround, loadThere, thereKey } from "./load";
import { OverGround } from "./over-ground";
import { openStage, type Stage } from "./stage";
import { Steering } from "./steering";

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
  const look = useUi((s) => s.mapGroundLook);
  const lines = useUi((s) => s.mapGroundLines);
  const water = useUi((s) => s.mapGroundWater);
  const unseen = useUi((s) => s.mapGroundUnseen);
  const hills = useUi((s) => s.mapGroundHills);
  const picked = useShell((s) => s.pages?.mapCut?.[props.area.name]);

  const all = useAllFloors();

  const box = useRef<HTMLDivElement>(null);
  const shown = useMapShown(props.state, props.level);

  const [stage, setStage] = useState<Stage | null>(null);
  /** The ground drawn, by its key: a new one each time it's drawn. */
  const [drawn, setDrawn] = useState<{ key: string } | null>(null);

  const key = groundKey(props.state, props.area.name, shown);

  const loaded = useLoad(loadGround, key, true);
  const told = useLoad(loadThere, thereKey(key, shown), true);

  const { area, frame } = props;
  const { age, floor } = props.level;
  const ground = loaded.status === "ok" ? loaded.data : null;
  // An area's other age stays up while this one loads. Another area doesn't.
  const mine = ground?.key.slice(1) === area.name ? ground : null;
  const picture = area.dungeon ? null : area.pictures[age];
  const at = drawn?.key.slice(1) === area.name ? mine : null;
  const top = all
    ? undefined
    : at?.head.floors.find((f) => f.label === floor)?.top;
  // What's there of another ground says nothing of this one.
  const there =
    told.status === "ok" && told.data.ground === drawn?.key ? told.data : null;
  // The slider's height or the floor's, the lower.
  const cut =
    top == null ? picked : Math.min(top, picked ?? Number.POSITIVE_INFINITY);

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
    let live = true;
    // With no picture to be had, its ground draws plain.
    const art = picture ? loadArt(picture, frame).catch(() => null) : null;
    void Promise.resolve(art).then((art) => {
      if (!live) return dropArt(art);
      stage.show(area.name, mine, frame, art);
      setDrawn({ key: mine.key });
    });
    return () => {
      live = false;
    };
  }, [stage, mine, key, area.name, picture, frame]);

  useEffect(() => {
    if (drawn && there)
      stage?.set({ there, look, lines, water, unseen, hills, cut });
  }, [stage, drawn, there, look, lines, water, unseen, hills, cut]);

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
      {stage && <Steering {...props} stage={stage} />}
      {stage && <Compass stage={stage} />}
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
