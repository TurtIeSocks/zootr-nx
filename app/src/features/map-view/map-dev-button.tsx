import { Bug } from "lucide-react";
import type { ComponentProps } from "react";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { toggleMapDev } from "@/lib/map/dev-mode";
import { MAC, MOD } from "@/lib/platform";
import { useDevTools } from "@/stores/config";
import { useUi } from "@/stores/ui";

/** The shortcut that toggles dev mode, as this platform writes it. */
const KEY = MAC ? `${MOD}⇧D` : `${MOD}Shift+D`;

/** Turns the map's dev mode on or off, under its settings and legend, with
 * the dev tools on. It subscribes to that. */
export function MapDevButton() {
  const devTools = useDevTools();

  if (!devTools) return null;

  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <DevToggle />
      </TooltipTrigger>
      <DevTip />
    </Tooltip>
  );
}

/** The button, lit while dev mode is on. Takes the tooltip trigger's props.
 * It subscribes to whether dev mode is on. */
function DevToggle(props: ComponentProps<typeof Button>) {
  const on = useUi((s) => s.mapDev);

  return (
    <Button
      size="icon-sm"
      variant={on ? "selected" : "secondary"}
      className="shadow-md"
      aria-label="Map dev mode"
      aria-pressed={on}
      {...props}
      onClick={(e) => {
        toggleMapDev();
        props.onClick?.(e);
      }}
    >
      <Bug />
    </Button>
  );
}

/** The tooltip, saying which way the toggle goes. It subscribes to whether
 * dev mode is on. */
function DevTip() {
  const on = useUi((s) => s.mapDev);

  return (
    <TooltipContent side="left">
      {`${on ? "Leave" : "Map"} dev mode (${KEY})`}
    </TooltipContent>
  );
}
