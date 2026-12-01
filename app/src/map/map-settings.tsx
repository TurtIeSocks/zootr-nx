import { Settings2 } from "lucide-react";
import type { ReactNode } from "react";
import { FILTERS, type Filter } from "@/checks/rows";
import { Help } from "@/components/help";
import { noteClass } from "@/components/styles";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { Segmented } from "@/components/ui/segmented";
import { Switch } from "@/components/ui/switch";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { ArrowColor } from "@/map/arrow-color";
import { KindIcon } from "@/map/check-icons";
import { KIND_ORDER, KINDS } from "@/map/check-kinds";
import { REVEAL_NOTES, REVEALS } from "@/map/reveal";
import { useUi } from "@/stores/ui";

/** Props for {@link MapSettings}. */
interface MapSettingsProps {
  filter: Filter;
  onFilter: (filter: Filter) => void;
  /** The reveal setting is on with no game to ask. */
  lost: boolean;
}

/** The map's settings, a click away over its corner: which checks it
 * pins, how much of it shows, the colour of Link's arrow, what each
 * pin's icon means, and whether a done pin shows what Link found. */
export function MapSettings({ filter, onFilter, lost }: MapSettingsProps) {
  const [reveal, setReveal] = useUi.usePath("mapReveal");
  const [found, setFound] = useUi.usePath("mapFound");
  return (
    <Popover>
      <Tooltip>
        <TooltipTrigger asChild>
          <PopoverTrigger asChild>
            <Button
              size="icon-sm"
              variant="secondary"
              className="shadow-md"
              aria-label="Map settings"
            >
              <Settings2 />
            </Button>
          </PopoverTrigger>
        </TooltipTrigger>
        <TooltipContent side="left">Map settings</TooltipContent>
      </Tooltip>
      <PopoverContent
        side="left"
        align="start"
        className="flex w-80 flex-col gap-3"
      >
        <div className="flex items-center justify-between">
          <h2 className="font-medium text-sm">Map</h2>
          <Help topic="map" />
        </div>
        <Setting label="Checks">
          <Segmented
            full
            aria-label="Checks"
            options={FILTERS}
            value={filter}
            onValueChange={onFilter}
          />
        </Setting>
        <Setting label="Show">
          <Segmented
            full
            aria-label="Show"
            options={REVEALS}
            value={reveal}
            onValueChange={setReveal}
          />
          <p className={noteClass}>
            {lost
              ? "No game running, so everything shows"
              : REVEAL_NOTES[reveal]}
          </p>
        </Setting>
        <div className="flex items-center justify-between">
          <Label>Link's marker</Label>
          <ArrowColor />
        </div>
        <Setting label="Icons">
          <ul className="grid grid-cols-2 gap-x-3 gap-y-1">
            {KIND_ORDER.map((k) => (
              <li key={k} className="flex items-center gap-1.5 text-xs">
                <svg
                  viewBox="0 0 24 24"
                  className="size-5 shrink-0"
                  aria-hidden
                >
                  <circle cx={12} cy={12} r={12} className="fill-ink-muted" />
                  <g color="var(--color-surface)">
                    <KindIcon kind={k} x={12} y={12} size={16} />
                  </g>
                </svg>
                {KINDS[k].label}
              </li>
            ))}
          </ul>
          <div className="flex items-center gap-2">
            <Switch id="map-found" checked={found} onCheckedChange={setFound} />
            <Label htmlFor="map-found" className="text-xs">
              Found items
            </Label>
          </div>
        </Setting>
      </PopoverContent>
    </Popover>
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
