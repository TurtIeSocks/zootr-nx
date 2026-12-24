import { ExternalLink, Radar } from "lucide-react";
import type { ComponentProps, ComponentType } from "react";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { ClearButton } from "@/features/map-view/clear-button";
import { MapDevButton } from "@/features/map-view/map-dev-button";
import { MapLayers } from "@/features/map-view/map-layers";
import { MapSettings } from "@/features/map-view/map-settings";
import { usePanel } from "@/features/map-view/panel-store";
import { PenButton } from "@/features/map-view/pen-button";
import { RulerButton } from "@/features/map-view/ruler-button";
import { RulerCard } from "@/features/map-view/ruler-card";
import { SelectionCard } from "@/features/map-view/selection-card";
import { call } from "@/lib/api";
import { useBusy, useRun } from "@/lib/request";

/** The controls over the map's top right corner. */
export function PanelCorner() {
  return (
    <>
      <PopOutButtons />
      <MapSettings />
      <MapLayers />
      <MapDevButton />
      <RulerButton />
      <PenButton />
      <ClearButton />
      <div className="absolute top-full right-0 mt-2 flex w-80 flex-col gap-2">
        <RulerCard />
        <SelectionCard />
      </div>
    </>
  );
}

/** Pops the map out, or the minimap over the game, where the panel allows
 * it. It subscribes to that. */
function PopOutButtons() {
  const popOut = usePanel((s) => s.popOut);

  if (!popOut) return null;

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
  const busy = useBusy();
  const run = useRun();

  return (
    <Button
      size="icon-sm"
      variant="secondary"
      className="shadow-md"
      aria-label={label}
      disabled={busy}
      {...props}
      onClick={(e) => {
        run(open);
        props.onClick?.(e);
      }}
    >
      <Icon />
    </Button>
  );
}
