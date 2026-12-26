import { useEffect, useMemo, useRef } from "react";
import type { DoorRow, MapState, Row, Stone } from "@/bindings";
import { MapControls } from "@/features/map-view/map-controls";
import { MapFoot } from "@/features/map-view/map-foot";
import { MapSvg } from "@/features/map-view/map-svg";
import { unseenNote } from "@/features/map-view/unseen-note";
import { useBack } from "@/features/map-view/use-back";
import { useHistory } from "@/features/map-view/use-history";
import { areaOf, frameOf, type Level, picturesOf } from "@/lib/map/levels";
import type { MapPlace } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** Props for {@link MapView}. */
interface MapViewProps {
  /** Where it is drawn, which its search and failed pictures are kept
   * under. */
  place: MapPlace;
  state: MapState;
  /** The rows the filter keeps: only theirs get pins. */
  rows: Row[];
  /** Every row, for the counts on badges. */
  all: Row[];
  doors: DoorRow[];
  level: Level;
  /** A level picked by hand. */
  onLevel: (level: Level) => void;
  picked: string | null;
  onPick: (row: Row) => void;
  /** The pointer or focus came onto a pin, or left it. */
  onHover?: (row: Row | null) => void;
  /** The seed's gossip stones, pinned where they stand. */
  stones?: Stone[];
  onPickStone?: (stone: Stone) => void;
  onHoverStone?: (stone: Stone | null) => void;
  /** Stacked over the map's top right corner. */
  corner?: React.ReactNode;
  /** Stacked at the middle of the right edge. */
  tools?: React.ReactNode;
  /** Over the bottom right corner, above the zoom buttons. */
  follow?: React.ReactNode;
  /** Shows the age picker. Off where the age is always Link's. */
  ages?: boolean;
  /** The map dragged or zoomed by hand. */
  onMove?: () => void;
  /** Areas, by name, drawn without their pictures: the pause map would
   * leave them out. */
  hidden?: Set<string>;
  /** Draws what each done check gave whatever the map's setting says. */
  art?: boolean;
  /** Keeps the zoom and pan under this name while the window's open, so
   * the map comes back as it was left. */
  keep?: string;
  /** Shows what the game's clock reads on the map's bottom edge, while
   * there's a game to read. */
  clock?: boolean;
}

/** The level as an SVG over its pictures, its controls over its corners:
 * wheel to zoom about the pointer, drag to pan, double-click to see it
 * whole. Link's mark, where the map around it follows him, draws itself
 * from the map's store. Its pins are memoized, so keep the callbacks
 * handed in stable. */
export function MapView({
  place,
  state,
  rows,
  all,
  doors,
  level,
  onLevel,
  picked,
  onPick,
  onMove,
  hidden,
  art,
  keep,
  corner,
  tools,
  follow,
  ages = true,
  onHover,
  stones = [],
  onPickStone,
  onHoverStone,
  clock,
}: MapViewProps) {
  const background = useUi((s) => s.mapBackground);

  const back = useHistory(place, state, level, onLevel);
  useBack(back);
  const zoomBy = useRef<((k: number) => void) | null>(null);

  const area = areaOf(state, level);
  const unseen = !!area && !!hidden?.has(area.name);
  const pictures = unseen ? [] : picturesOf(state, level);

  const frame = useMemo(() => frameOf(state, level), [state, level]);

  const note = !frame
    ? "No map art for this area"
    : unseen && area
      ? capital(unseenNote(area))
      : area?.plan
        ? "No map art: its floor plan"
        : null;

  // A new level tries its pictures afresh, and the map going forgets them.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new level tries its pictures afresh
  useEffect(
    () => () => useShell.setPath(`pages.mapView.${place}.missing`, undefined),
    [level, place],
  );

  // The search ends with the map.
  useEffect(
    () => () => {
      useShell.setPath(`pages.mapView.${place}.query`, undefined);
      useShell.setPath(`pages.mapView.${place}.open`, undefined);
    },
    [place],
  );

  return (
    <div
      className="relative min-h-0 flex-1 overflow-hidden"
      style={background ? { background } : undefined}
    >
      <MapSvg
        state={state}
        rows={rows}
        all={all}
        doors={doors}
        level={level}
        area={area}
        frame={frame}
        pictures={pictures}
        onMissing={(name) =>
          useShell.setPath(`pages.mapView.${place}.missing`, (m = []) => [
            ...m,
            name,
          ])
        }
        onLevel={onLevel}
        picked={picked}
        onPick={onPick}
        onHover={onHover}
        stones={stones}
        onPickStone={onPickStone}
        onHoverStone={onHoverStone}
        onMove={onMove}
        hidden={hidden}
        art={art}
        keep={keep}
        zoomBy={zoomBy}
      />
      <MapControls
        place={place}
        state={state}
        level={level}
        onLevel={onLevel}
        area={area}
        frame={frame}
        back={back}
        corner={corner}
        tools={tools}
        follow={follow}
        ages={ages}
        zoomBy={zoomBy}
      />
      <MapFoot
        place={place}
        note={note}
        pictures={pictures.length}
        clock={clock}
      />
    </div>
  );
}
