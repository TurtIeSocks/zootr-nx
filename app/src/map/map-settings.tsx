import { Settings2 } from "lucide-react";
import type { ReactNode } from "react";
import { FILTERS } from "@/checks/rows";
import { Help } from "@/components/help";
import { noteClass } from "@/components/styles";
import { Label } from "@/components/ui/label";
import { Segmented } from "@/components/ui/segmented";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { ArrowColor } from "@/map/arrow-color";
import { CornerPopover } from "@/map/corner-popover";
import { MapBackground } from "@/map/map-background";
import { usePanel } from "@/map/panel-store";
import { PIN_SIZE } from "@/map/pin-size";
import { REVEAL_NOTES, REVEALS } from "@/map/reveal";
import { useUi } from "@/stores/ui";

/** The map's settings, a click away over its corner: which checks it
 * pins, how big they are, how much of it shows, the colour of Link's arrow
 * and of what the maps draw on, and whether a done pin shows what Link
 * found. */
export function MapSettings() {
  const [filter, setFilter] = useUi.usePath(usePanel((s) => s.filter));
  const lost = usePanel((s) => s.lost);
  // Dev mode shows every check, whatever these say.
  const dev = usePanel((s) => s.dev.on);
  const [reveal, setReveal] = useUi.usePath("mapReveal");
  const [size, setSize] = useUi.usePath("mapPinSize");
  const [found, setFound] = useUi.usePath("mapFound");
  return (
    <CornerPopover
      Icon={Settings2}
      label="Map settings"
      title="Map"
      aside={<Help topic="map" />}
    >
      <Setting label="Checks">
        <Segmented
          full
          aria-label="Checks"
          options={FILTERS}
          value={filter}
          onValueChange={setFilter}
          disabled={dev}
        />
      </Setting>
      <Setting label="Size">
        <div className="flex items-center gap-3">
          <Slider
            aria-label="Check size"
            min={PIN_SIZE.min}
            max={PIN_SIZE.max}
            step={PIN_SIZE.step}
            value={[size]}
            onValueChange={([n = 1]) => setSize(n)}
          />
          <span className="w-10 shrink-0 text-right text-xs tabular-nums text-ink-faint">
            {Math.round(size * 100)}%
          </span>
        </div>
      </Setting>
      <Setting label="Show">
        <Segmented
          full
          aria-label="Show"
          options={REVEALS}
          value={reveal}
          onValueChange={setReveal}
          disabled={dev}
        />
        <p className={noteClass}>
          {dev
            ? "Dev mode shows every check and area"
            : lost
              ? "No game running, so everything shows"
              : REVEAL_NOTES[reveal]}
        </p>
      </Setting>
      <div className="flex items-center justify-between">
        <Label>Link's marker</Label>
        <ArrowColor />
      </div>
      <MapBackground />
      <div className="flex items-center justify-between">
        <Label htmlFor="map-found">Found items</Label>
        <Switch id="map-found" checked={found} onCheckedChange={setFound} />
      </div>
    </CornerPopover>
  );
}

/** A setting's name over its control. */
function Setting({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1.5">
      <Label>{label}</Label>
      {children}
    </div>
  );
}
