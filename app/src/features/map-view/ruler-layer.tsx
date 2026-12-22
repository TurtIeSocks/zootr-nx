import type { Area } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import { RulerLine } from "@/features/map-view/ruler-line";
import { sheetOf } from "@/features/map-view/ruler-tool";
import { toWorld } from "@/features/map-view/use-zoom";
import type { Box, Level } from "@/lib/map/levels";
import { useDevTools } from "@/stores/config";
import { aim, place, type Sheet, unplace } from "@/stores/measure";
import { useShell } from "@/stores/shell";

/** Props for {@link RulerLayer}. */
interface RulerLayerProps {
  /** The area shown, none on the world map. */
  area: Area | undefined;
  level: Level;
  frame: Box;
  r: number;
}

/** The measurement on the map (measuring tools spec, part 3), over every
 * other layer, with Developer Tools on: its line and the reaches along it,
 * and while the ruler is out, the surface its clicks land on. Not on the
 * minimap, nor a map outside a panel, which has no ruler button. */
export function RulerLayer({ area, level, frame, r }: RulerLayerProps) {
  const devTools = useDevTools();

  const panel = usePanel((s) => s.synced && !s.bare);

  const sheet = sheetOf(area, level);

  if (!devTools || !panel || !sheet) return null;

  return (
    <g data-ruler>
      <Surface sheet={sheet} frame={frame} />
      <RulerLine sheet={sheet} r={r} />
    </g>
  );
}

/** While the ruler is out, the map under its clicks. A double-click's
 * second click takes the first back, as the double-click resets the
 * view. */
function Surface({ sheet, frame }: { sheet: Sheet; frame: Box }) {
  const on = useShell((s) => s.pages?.ruler);

  if (!on) return null;

  const at = (e: React.MouseEvent<SVGRectElement>) =>
    toWorld(e.currentTarget.ownerSVGElement, e.clientX, e.clientY);

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the map's surface, where a click puts an end
    <rect
      data-ruler-surface
      x={frame[0]}
      y={frame[1]}
      width={frame[2]}
      height={frame[3]}
      fill="transparent"
      className="pointer-events-auto cursor-crosshair"
      onClick={(e) => {
        if (e.detail > 1) return unplace();
        const p = at(e);
        if (p) place(sheet, p);
      }}
      onPointerMove={(e) => {
        const p = at(e);
        if (p) aim(sheet, p);
      }}
    />
  );
}
