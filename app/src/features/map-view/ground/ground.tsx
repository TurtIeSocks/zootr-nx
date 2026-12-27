import { type RefObject, useEffect, useRef, useState } from "react";
import type { Area } from "@/bindings";
import { GLASS } from "@/features/map-view/glass";
import type { Box, Level } from "@/lib/map/levels";
import { useLoad } from "@/lib/use-load";
import { cn } from "@/lib/utils";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";
import { dropArt, loadArt } from "./art";
import { Compass } from "./compass";
import { GroundTip } from "./ground-tip";
import { groundKey, loadGround } from "./load";
import { openStage, type Stage } from "./stage";
import { Steering } from "./steering";

/** Props for {@link Ground}. */
interface GroundProps {
  area: Area;
  frame: Box;
  age: Level["age"];
  /** The map dragged, turned or zoomed by hand. */
  onMove?: () => void;
  /** Takes the function that zooms the map by a factor, for its buttons. */
  zoomBy: RefObject<((k: number) => void) | null>;
}

/** `area` in 3D, in place of its flat picture (map in 3D spec, 1 and 2): drag
 * to move over the ground, right-drag to turn, wheel to zoom to the
 * pointer, double-click to see it whole. A click on nothing closes dev
 * mode's card. */
export function Ground({ area, frame, age, onMove, zoomBy }: GroundProps) {
  const look = useUi((s) => s.mapGroundLook);
  const lines = useUi((s) => s.mapGroundLines);
  const water = useUi((s) => s.mapGroundWater);
  const unseen = useUi((s) => s.mapGroundUnseen);
  const hills = useUi((s) => s.mapGroundHills);
  const cut = useShell((s) => s.pages?.mapCut?.[area.name]);

  const box = useRef<HTMLDivElement>(null);
  const loaded = useLoad(loadGround, groundKey(area.name, age), true);

  const [stage, setStage] = useState<Stage | null>(null);
  /** The ground drawn, by its key: a new one each time it's drawn. */
  const [drawn, setDrawn] = useState<{ key: string } | null>(null);

  const ground = loaded.status === "ok" ? loaded.data : null;
  // An area's other age stays up while this one loads. Another area doesn't.
  const mine = ground?.key.slice(1) === area.name ? ground : null;
  const picture = area.dungeon ? null : area.pictures[age];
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
    if (!stage || mine?.key !== groundKey(area.name, age)) return;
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
  }, [stage, mine, area.name, age, picture, frame]);

  useEffect(() => {
    if (drawn) stage?.set({ look, lines, water, unseen, hills, cut });
  }, [stage, drawn, look, lines, water, unseen, hills, cut]);

  return (
    <div
      ref={box}
      role="img"
      aria-label={`Map of ${area.label} in 3D`}
      className="absolute inset-0 cursor-grab touch-none select-none active:cursor-grabbing"
    >
      {stage && <Steering stage={stage} onMove={onMove} zoomBy={zoomBy} />}
      {stage && <Compass stage={stage} />}
      {stage && at && (
        <GroundTip
          stage={stage}
          area={area.name}
          child={age === 0}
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
