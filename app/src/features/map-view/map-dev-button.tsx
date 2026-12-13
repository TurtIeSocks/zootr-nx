import { Bug } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { toggleMapDev } from "@/lib/map/dev-mode";
import { MAC, MOD } from "@/lib/platform";
import { useUi } from "@/stores/ui";

/** The shortcut that toggles dev mode, as this platform writes it. */
const KEY = MAC ? `${MOD}⇧D` : `${MOD}Shift+D`;

/** Turns the map's dev mode on or off, under its settings and legend. */
export function MapDevButton() {
  const on = useUi((s) => s.mapDev);
  const tip = `${on ? "Leave" : "Map"} dev mode (${KEY})`;
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          size="icon-sm"
          variant={on ? "selected" : "secondary"}
          className="shadow-md"
          aria-label="Map dev mode"
          aria-pressed={on}
          onClick={toggleMapDev}
        >
          <Bug />
        </Button>
      </TooltipTrigger>
      <TooltipContent side="left">{tip}</TooltipContent>
    </Tooltip>
  );
}
