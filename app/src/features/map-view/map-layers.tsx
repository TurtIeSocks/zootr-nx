import { Layers } from "lucide-react";
import { memo, type ReactNode } from "react";
import type { CheckKind } from "@/bindings";
import { AllNone } from "@/components/checklist";
import { CheckboxField } from "@/components/toggle-field";
import { CornerPopover } from "@/features/map-view/corner-popover";
import { KindIcon } from "@/features/map-view/kind-icon";
import { KIND_ORDER, KINDS } from "@/lib/map/check-kinds";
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
 * with a box per kind, so a kind you don't want stops getting pins. Under
 * them, the Dream World's checks of every kind, and the unshuffled pins. */
export function MapLayers() {
  const hiddenKinds = useUi((s) => s.mapHiddenKinds.length);
  const dreamWorld = useUi((s) => s.mapDreamWorld);

  const hiddenCount = hiddenKinds + (dreamWorld ? 0 : 1);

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
            on ? hiddenKinds > 0 : hiddenKinds < KIND_ORDER.length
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
      <LayerBox layer="mapDreamWorld" label="Dream World checks" />
      <LayerBox layer="mapSkulltulas" label="Gold Skulltula locations" />
      <LayerBox layer="mapHeartPieces" label="Piece of Heart locations" />
    </CornerPopover>
  );
}

/** The box of a layer that's no one kind's. It subscribes to that layer. */
function LayerBox({
  layer,
  label,
}: {
  layer: "mapDreamWorld" | "mapSkulltulas" | "mapHeartPieces";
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
