import { Settings2 } from "lucide-react";
import type { ReactNode } from "react";
import { Help } from "@/components/help";
import { noteClass } from "@/components/styles";
import { Label } from "@/components/ui/label";
import { OptionSelect } from "@/components/ui/option-select";
import { Switch } from "@/components/ui/switch";
import { ArrowColor } from "@/features/map-view/arrow-color";
import { CornerPopover } from "@/features/map-view/corner-popover";
import { MapBackground } from "@/features/map-view/map-background";
import { MapSizes } from "@/features/map-view/map-sizes";
import { KNOWN_PATHS, usePanel } from "@/features/map-view/panel-store";
import { FILTERS, KNOWN_FILTERS } from "@/lib/checks/rows";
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
        <div className="flex gap-1.5">
          <FilterOptions />
          <KnownOptions />
        </div>
      </Setting>
      <MapSizes />
      <Setting label="Show" note={<RevealNote />}>
        <RevealOptions />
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
      aria-label="Checks"
      className="w-28 min-w-0 shrink-0"
      options={FILTERS}
      value={filter}
      onValueChange={setFilter}
      disabled={dev}
    />
  );
}

/** What the map does with the checks Link knows, on top of the filter
 * beside it. It subscribes to that filter, and to dev mode, which shows
 * every check whatever it says. */
function KnownOptions() {
  const [known, setKnown] = useUi.usePath(
    KNOWN_PATHS[usePanel((s) => s.filter)],
  );

  const dev = usePanel((s) => s.dev.on);

  return (
    <OptionSelect
      aria-label="Known filter"
      className="w-32 min-w-0 shrink-0"
      options={KNOWN_FILTERS}
      value={known}
      onValueChange={setKnown}
      disabled={dev}
    />
  );
}

/** How much of the map shows. It subscribes to the reveal setting, and to
 * dev mode, which shows everything whatever it says. */
function RevealOptions() {
  const [reveal, setReveal] = useUi.usePath("mapReveal");

  const dev = usePanel((s) => s.dev.on);

  return (
    <OptionSelect
      aria-label="Show"
      className="shrink-0"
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

/** Props for {@link Setting}. */
interface SettingProps {
  label: string;
  /** What the setting means now, under its name. */
  note?: ReactNode;
  children: ReactNode;
}

/** A setting's name, and any note, beside its control. */
function Setting({ label, note, children }: SettingProps) {
  return (
    <div className="flex items-center justify-between gap-3">
      <div className="flex min-w-0 flex-col gap-0.5">
        <Label>{label}</Label>
        {note}
      </div>
      {children}
    </div>
  );
}
