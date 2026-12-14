import { ExternalLink, Radar } from "lucide-react";
import type { ComponentProps, ComponentType } from "react";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { MapDevButton } from "@/features/map-view/map-dev-button";
import { MapLayers } from "@/features/map-view/map-layers";
import { MapSettings } from "@/features/map-view/map-settings";
import { usePanel } from "@/features/map-view/panel-store";
import { call } from "@/lib/api";
import { useRequest } from "@/lib/request";
import { useDevTools } from "@/stores/config";

/** The controls over the map's top right corner. */
export function PanelCorner() {
  const popOut = usePanel((s) => s.popOut);
  const devTools = useDevTools();

  return (
    <>
      {popOut && <PopOutButtons />}
      <MapSettings />
      <MapLayers />
      {devTools && <MapDevButton />}
    </>
  );
}

/** Pops the map out, or the minimap over the game. */
function PopOutButtons() {
  return (
    <>
      <PopOutButton
        label="Pop out"
        tip="Pop the map out"
        Icon={ExternalLink}
        open={() => call(commands.mapPopOut())}
      />
      <PopOutButton
        label="Minimap"
        tip="A minimap over the game, in place of its own"
        Icon={Radar}
        open={() => call(commands.minimapPopOut())}
      />
    </>
  );
}

/** Props for {@link PopOutButton}. */
interface PopOutButtonProps {
  label: string;
  tip: string;
  Icon: ComponentType;
  /** Opens the window. */
  open: () => Promise<unknown>;
}

/** One pop out button, with its tooltip. */
function PopOutButton({ label, tip, Icon, open }: PopOutButtonProps) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <PopOutTrigger label={label} Icon={Icon} open={open} />
      </TooltipTrigger>
      <TooltipContent side="left">{tip}</TooltipContent>
    </Tooltip>
  );
}

/** The button itself, off while a window opens. Takes the tooltip trigger's
 * props. It subscribes to the panel's request. */
function PopOutTrigger({
  label,
  Icon,
  open,
  ...props
}: Omit<PopOutButtonProps, "tip"> & ComponentProps<typeof Button>) {
  const popping = useRequest();

  return (
    <Button
      size="icon-sm"
      variant="secondary"
      className="shadow-md"
      aria-label={label}
      disabled={popping.busy}
      {...props}
      onClick={(e) => {
        popping.run(open);
        props.onClick?.(e);
      }}
    >
      <Icon />
    </Button>
  );
}
