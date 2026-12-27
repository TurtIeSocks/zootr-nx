import type { Area } from "@/bindings";
import { MapSurface } from "@/features/map-view/map-surface";
import { usePanel } from "@/features/map-view/panel-store";
import { RulerLine } from "@/features/map-view/ruler-line";
import { sheetOf } from "@/features/map-view/ruler-tool";
import { floorOn, useView3d } from "@/features/map-view/view-3d";
import type { Box, Level } from "@/lib/map/levels";
import type { Corner } from "@/lib/map/rings";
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

/** While the ruler is out, the map under its clicks: in 3D each is on the
 * floor there. */
function Surface({ sheet, frame }: { sheet: Sheet; frame: Box }) {
  const on = useShell((s) => s.pages?.ruler);

  const view = useView3d();

  if (!on) return null;

  const under = (p: Corner) => ({
    ...sheet,
    floor: floorOn(view, p, sheet.floor),
  });

  return (
    <MapSurface
      tool="ruler"
      frame={frame}
      onPoint={(p) => place(under(p), p)}
      onTwice={unplace}
      onAim={(p) => aim(under(p), p)}
    />
  );
}
