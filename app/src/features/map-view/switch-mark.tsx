import { markKey } from "@/features/map-view/marks";
import { usePanelStore } from "@/features/map-view/panel-store";
import { SwitchGlyph } from "@/features/map-view/switch-glyph";

/** Props for {@link SwitchMark}. */
interface SwitchMarkProps {
  hash: number;
  name: string;
  map: string;
  x: number;
  z: number;
  r: number;
  onOpen: () => void;
}

/** A switch on the map, a plate with its button. Its card opens on hover,
 * and a click does `onOpen`. */
export function SwitchMark({
  hash,
  name,
  map,
  x,
  z,
  r,
  onOpen,
}: SwitchMarkProps) {
  const { enter, leave } = usePanelStore().getState();

  const pin = markKey({ kind: "switch", map, id: `${hash}` });

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      data-switch={hash}
      data-pin={pin}
      role="button"
      tabIndex={-1}
      aria-label={`Switch: ${name}`}
      className="pointer-events-auto cursor-pointer"
      // Not while a drag pans the map.
      onPointerEnter={(e) => !e.buttons && enter(pin)}
      onPointerLeave={leave}
      onClick={() => {
        leave();
        onOpen();
      }}
    >
      <SwitchGlyph x={x} z={z} r={r} />
    </g>
  );
}
