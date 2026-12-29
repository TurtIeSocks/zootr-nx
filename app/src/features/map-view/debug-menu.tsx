import { Bug } from "lucide-react";
import type { ReactNode } from "react";
import { CheckboxField, SwitchField } from "@/components/toggle-field";
import { CornerPopover } from "@/features/map-view/corner-popover";
import type { DebugLayer } from "@/features/map-view/debug-layers";
import { GroundSection } from "@/features/map-view/ground-section";
import { RULE_LOOKS, RULE_ORDER } from "@/features/map-view/rule-looks";
import { SignsLabel } from "@/features/map-view/signs-label";
import { ZoneFill } from "@/features/map-view/zone-fill";
import { toggleMapDev } from "@/lib/map/dev-mode";
import { MAC, MOD } from "@/lib/platform";
import { cn } from "@/lib/utils";
import { useDevTools } from "@/stores/config";
import { useUi } from "@/stores/ui";

/** The shortcut that turns debug on and off, as this platform writes it. */
const KEY = MAC ? `${MOD}⇧D` : `${MOD}Shift+D`;

/** Each layer the menu lists, in its order. */
const LAYERS: { layer: DebugLayer; label: ReactNode }[] = [
  { layer: "mapGameRooms", label: "Rooms" },
  { layer: "mapZones", label: "Zones" },
  { layer: "mapDoors", label: "Doors" },
  { layer: "mapLinks", label: "Links" },
  { layer: "mapFloorZones", label: "Floor types" },
  { layer: "mapLandmarks", label: "Landmarks" },
  { layer: "mapObjects", label: "Objects" },
  { layer: "mapDerived", label: "Derived pieces" },
  { layer: "mapHooks", label: "Hookshot reach" },
  { layer: "mapSigns", label: <SignsLabel /> },
];

/** The map's Debug menu (map debug tools spec, 1), with Developer Tools on:
 * its switch, its layers and what each pin's colour means. */
export function DebugMenu() {
  const on = useUi((s) => s.mapDev);

  const devTools = useDevTools();

  if (!devTools) return null;

  return (
    <CornerPopover
      Icon={Bug}
      label="Debug"
      tip={`Debug (${KEY} turns it ${on ? "off" : "on"})`}
      title="Debug"
      lit={on}
      aside={<EnabledSwitch />}
    >
      <ul className="grid grid-cols-2 gap-x-3 gap-y-2">
        {LAYERS.map(({ layer, label }) => (
          <li key={layer}>
            <LayerBox layer={layer} label={label} />
          </li>
        ))}
      </ul>
      <ZoneFill />
      <GroundSection />
      <PinColours />
    </CornerPopover>
  );
}

/** Turns debug on or off, in every map window. */
function EnabledSwitch() {
  const on = useUi((s) => s.mapDev);

  return (
    <SwitchField
      id="map-debug"
      label="Enabled"
      className="flex-row-reverse"
      checked={on}
      onChange={toggleMapDev}
    />
  );
}

/** Props for {@link LayerBox}. */
interface LayerBoxProps {
  layer: DebugLayer;
  label: ReactNode;
}

/** A layer's box, off limits while debug is off. */
function LayerBox({ layer, label }: LayerBoxProps) {
  const shown = useUi((s) => s[layer]);
  const debug = useUi((s) => s.mapDev);

  return (
    <CheckboxField
      className="gap-1.5 text-xs"
      checked={shown}
      disabled={!debug}
      onChange={(on) => useUi.setPath(layer, on)}
      label={label}
    />
  );
}

/** What each pin's colour says of its check's rule. */
function PinColours() {
  return (
    <section aria-label="Pin colours">
      <h3 className="mb-1 font-medium text-xs">Pin colours</h3>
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
    </section>
  );
}
