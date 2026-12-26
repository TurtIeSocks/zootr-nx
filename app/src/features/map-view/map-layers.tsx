import { Layers } from "lucide-react";
import { memo, type ReactNode } from "react";
import type { CheckKind } from "@/bindings";
import { AllNone } from "@/components/checklist";
import { CheckboxField } from "@/components/toggle-field";
import { CornerPopover } from "@/features/map-view/corner-popover";
import { useGameRoomsLayer } from "@/features/map-view/game-rooms-data";
import { KindIcon } from "@/features/map-view/kind-icon";
import { usePanel } from "@/features/map-view/panel-store";
import { RULE_LOOKS, RULE_ORDER } from "@/features/map-view/rule-looks";
import { KIND_ORDER, KINDS } from "@/lib/map/check-kinds";
import { cn } from "@/lib/utils";
import { setHiddenKinds, useUi } from "@/stores/ui";

/** A kind's mark: its icon on the disc a pin draws on. */
const mark = (kind: CheckKind): ReactNode => (
  <svg viewBox="0 0 24 24" className="size-5 shrink-0" aria-hidden>
    <circle cx={12} cy={12} r={12} className="fill-ink-muted" />
    <g color="var(--color-surface)">
      <KindIcon kind={kind} x={12} y={12} size={16} />
    </g>
  </svg>
);

/** The map's check kinds, each one a layer: the icons the legend used, now
 * with a box per kind, so a kind you don't want stops getting pins. In dev
 * mode it also says what each pin's colour says of its rule. */
export function MapLayers() {
  const hiddenCount = useUi((s) => s.mapHiddenKinds.length);

  return (
    <CornerPopover
      Icon={Layers}
      label={
        hiddenCount > 0 ? `Check layers, ${hiddenCount} hidden` : "Check layers"
      }
      aside={
        <AllNone
          of="Layers"
          className="p-0"
          would={(on) =>
            on ? hiddenCount > 0 : hiddenCount < KIND_ORDER.length
          }
          onPick={(on) => setHiddenKinds(on)}
        />
      }
      title="Layers"
      badge={hiddenCount}
    >
      <ul className="grid grid-cols-2 gap-x-3 gap-y-1">
        {KIND_ORDER.map((k) => (
          <li key={k}>
            <LayerCheckbox key={k} kind={k} />
          </li>
        ))}
      </ul>
      <LayerBox layer="mapSkulltulas" label="Gold Skulltula locations" />
      <LayerBox layer="mapHeartPieces" label="Piece of Heart locations" />
      <GameRoomsBox />
      <LayerBox layer="mapFloorZones" label="Floor zones (game)" />
      <LayerBox layer="mapObjects" label="Objects (game)" />
      <LayerBox layer="mapHooks" label="Hookshot reach (game)" />
      <DevLegend />
    </CornerPopover>
  );
}

function DevLegend() {
  const dev = usePanel((s) => s.dev.on);

  if (!dev) return null;

  return (
    <>
      <p className="mt-3 mb-1 font-medium text-xs">Rule (dev mode)</p>
      <ul className="grid grid-cols-2 gap-x-3 gap-y-1">
        {RULE_ORDER.map((r) => (
          <li key={r} className="flex items-center gap-1.5 text-xs">
            <svg
              viewBox="0 0 24 24"
              className={cn("size-4 shrink-0", RULE_LOOKS[r].className)}
              aria-hidden
            >
              <circle cx={12} cy={12} r={11} fill="currentColor" />
            </svg>
            {RULE_LOOKS[r].label}
          </li>
        ))}
      </ul>
      <LayerBox layer="mapDerived" label="Derived pieces" />
      <LayerBox layer="mapDoors" label="Doors" />
      <LayerBox layer="mapLandmarks" label="Landmarks: what asks a skill" />
    </>
  );
}

/** The Rooms (game) layer's box. It subscribes to which one turns it on. */
function GameRoomsBox() {
  const layer = useGameRoomsLayer();

  return <LayerBox layer={layer} label="Rooms (game)" />;
}

/** A layer's box. It subscribes to that layer. */
function LayerBox({
  layer,
  label,
}: {
  layer:
    | "mapSkulltulas"
    | "mapHeartPieces"
    | "mapGameRooms"
    | "mapDevGameRooms"
    | "mapFloorZones"
    | "mapObjects"
    | "mapHooks"
    | "mapDerived"
    | "mapDoors"
    | "mapLandmarks";
  label: string;
}) {
  const shown = useUi((s) => s[layer]);

  return (
    <CheckboxField
      className="mt-2 gap-1.5 text-xs"
      checked={shown}
      onChange={(on) => useUi.setPath(layer, on)}
      label={label}
    />
  );
}

/** One kind's box. Memoized and reading its own kind's state, so a box
 * ticked redraws only itself, not the other kinds beside it. */
const LayerCheckbox = memo(function LayerCheckbox({
  kind,
}: {
  kind: CheckKind;
}) {
  const shown = useUi((s) => !s.mapHiddenKinds.includes(kind));

  return (
    <CheckboxField
      className="gap-1.5 text-xs"
      checked={shown}
      onChange={(on) => setHiddenKinds(on, kind)}
      label={
        <>
          {mark(kind)}
          {KINDS[kind].label}
        </>
      }
    />
  );
});
