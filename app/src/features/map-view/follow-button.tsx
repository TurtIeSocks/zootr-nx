import { Locate, LocateFixed, LocateOff } from "lucide-react";
import type { ComponentProps } from "react";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { usePanel, usePanelStore } from "@/features/map-view/panel-store";
import { step, useMode } from "@/features/map-view/use-follow";
import { levelOf } from "@/lib/map/follow";

/** What the button shows in each mode: its look, icon, name and tooltip. */
const LOOKS = {
  off: {
    variant: "secondary",
    Icon: Locate,
    name: "Follow",
    tip: "Follow Link",
  },
  following: {
    variant: "default",
    Icon: LocateFixed,
    name: "Following",
    tip: "Following Link. Click to stop",
  },
  on: {
    variant: "selected",
    Icon: Locate,
    name: "Follow",
    tip: "Back to Link",
  },
} as const;

/** Whether Follow is on with no game to follow. */
function useLost() {
  const start = usePanel((s) => s.mode);
  const mode = useMode(start);

  return usePanel((s) => s.here === null) && mode !== "off";
}

/** The Follow button for over the map, its state in its tooltip. */
export function FollowButton() {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <FollowTrigger />
      </TooltipTrigger>
      <FollowTip />
    </Tooltip>
  );
}

/** The button itself, in its mode's look. Takes the tooltip trigger's
 * props. It shows its mode and whether the game's lost. */
function FollowTrigger(props: ComponentProps<typeof Button>) {
  const store = usePanelStore();
  const start = usePanel((s) => s.mode);
  const mode = useMode(start);
  const lost = useLost();

  const look = LOOKS[mode];
  const Icon = lost ? LocateOff : look.Icon;
  const press = () => {
    const { state, here } = store.getState();
    step(start, { type: "button", level: here ? levelOf(state, here) : null });
  };

  return (
    <Button
      size="icon-sm"
      variant={look.variant}
      className="shadow-md"
      aria-label={lost ? "No game" : look.name}
      aria-pressed={mode === "following"}
      {...props}
      onClick={(e) => {
        press();
        props.onClick?.(e);
      }}
    >
      <Icon />
    </Button>
  );
}

/** The tooltip's words for the mode. It shows its mode and whether the
 * game's lost. */
function FollowTip() {
  const start = usePanel((s) => s.mode);
  const mode = useMode(start);
  const lost = useLost();

  return (
    <TooltipContent side="left">
      {lost ? "No game running" : LOOKS[mode].tip}
    </TooltipContent>
  );
}
