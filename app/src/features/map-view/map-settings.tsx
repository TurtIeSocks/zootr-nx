import { Settings2 } from "lucide-react";
import type { ReactNode } from "react";
import { Help } from "@/components/help";
import { noteClass } from "@/components/styles";
import { Label } from "@/components/ui/label";
import { OptionSelect } from "@/components/ui/option-select";
import { Segmented } from "@/components/ui/segmented";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { ArrowColor } from "@/features/map-view/arrow-color";
import { CornerPopover } from "@/features/map-view/corner-popover";
import { MapBackground } from "@/features/map-view/map-background";
import { usePanel } from "@/features/map-view/panel-store";
import { PIN_SIZE } from "@/features/map-view/pin-size";
import { FILTERS } from "@/lib/checks/rows";
import { REVEAL_NOTES, REVEALS } from "@/lib/map/reveal";
import { useUi } from "@/stores/ui";

/** The map's settings, a click away over its corner: which checks it
 * pins, how big they are, how much of it shows, the colour of Link's arrow
 * and of what the maps draw on, and whether a done pin shows what Link
 * found. */
export function MapSettings() {
  return (
    <CornerPopover
      Icon={Settings2}
      label="Map settings"
      title="Map"
      aside={<Help topic="map" />}
    >
      <Setting label="Checks">
        <FilterOptions />
      </Setting>
      <Setting label="Size">
        <div className="flex items-center gap-3">
          <SizeSlider />
          <SizePercent />
        </div>
      </Setting>
      <Setting label="Show">
        <RevealOptions />
        <RevealNote />
      </Setting>
      <div className="flex items-center justify-between">
        <Label>Link's marker</Label>
        <ArrowColor />
      </div>
      <MapBackground />
      <div className="flex items-center justify-between">
        <Label htmlFor="map-found">Found items</Label>
        <FoundSwitch />
      </div>
    </CornerPopover>
  );
}

/** Which checks the map pins. It subscribes to that filter, and to dev
 * mode, which shows every check whatever it says. */
function FilterOptions() {
  const [filter, setFilter] = useUi.usePath(usePanel((s) => s.filter));

  const dev = usePanel((s) => s.dev.on);

  return (
    <OptionSelect
      full
      aria-label="Checks"
      options={FILTERS}
      value={filter}
      onValueChange={setFilter}
      disabled={dev}
    />
  );
}

/** The slider for how big the pins are. It subscribes to the size. */
function SizeSlider() {
  const [size, setSize] = useUi.usePath("mapPinSize");

  return (
    <Slider
      aria-label="Check size"
      min={PIN_SIZE.min}
      max={PIN_SIZE.max}
      step={PIN_SIZE.step}
      value={[size]}
      onValueChange={([n = 1]) => setSize(n)}
    />
  );
}

/** The pin size as a percentage. It subscribes to the size. */
function SizePercent() {
  const size = useUi((s) => s.mapPinSize);

  return (
    <span className="w-10 shrink-0 text-right text-xs tabular-nums text-ink-faint">
      {Math.round(size * 100)}%
    </span>
  );
}

/** How much of the map shows. It subscribes to the reveal setting, and to
 * dev mode, which shows everything whatever it says. */
function RevealOptions() {
  const [reveal, setReveal] = useUi.usePath("mapReveal");

  const dev = usePanel((s) => s.dev.on);

  return (
    <Segmented
      full
      aria-label="Show"
      options={REVEALS}
      value={reveal}
      onValueChange={setReveal}
      disabled={dev}
    />
  );
}

/** What the reveal setting means now. It subscribes to the setting, to dev
 * mode and to whether the game is lost. */
function RevealNote() {
  const reveal = useUi((s) => s.mapReveal);

  const lost = usePanel((s) => s.lost);
  const dev = usePanel((s) => s.dev.on);

  return (
    <p className={noteClass}>
      {dev
        ? "Dev mode shows every check and area"
        : lost
          ? "No game running, so everything shows"
          : REVEAL_NOTES[reveal]}
    </p>
  );
}

/** The switch for whether a done pin shows what Link found. It subscribes
 * to that. */
function FoundSwitch() {
  const [found, setFound] = useUi.usePath("mapFound");

  return <Switch id="map-found" checked={found} onCheckedChange={setFound} />;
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
