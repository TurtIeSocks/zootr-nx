import { Eye, EyeOff } from "lucide-react";
import { useEffect, useState } from "react";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { useUi } from "@/stores/ui";

/** How often the map asks which maps Link has found, in ms. */
const POLL = 2000;

/** The dungeons the map leaves the floors out of, while the setting is on
 * and a game runs, and the button that turns it on. With no game it
 * leaves out none, since it can't tell. */
export function useUnmapped() {
  const [on, setOn] = useUi.usePath("hideUnmapped");
  /** The dungeons with no map found: null with no game. */
  const [unfound, setUnfound] = useState<string[] | null>([]);
  useEffect(() => {
    if (!on) return;
    let live = true;
    const ask = async () => {
      const found = await commands.mapUnfound();
      if (live) setUnfound(found.status === "ok" ? found.data : null);
    };
    void ask();
    const timer = setInterval(ask, POLL);
    return () => {
      live = false;
      clearInterval(timer);
      setUnfound([]);
    };
  }, [on]);
  const lost = on && unfound === null;
  const tip = !on
    ? "Hide dungeons until their map is found"
    : lost
      ? "No game running, so every dungeon shows"
      : "Hiding dungeons until their map is found. Click to show all";
  return {
    hidden: on ? (unfound ?? []) : [],
    /** An icon button for over the map, its state in its tooltip. */
    button: (
      <Tooltip>
        <TooltipTrigger asChild>
          <Button
            size="icon-sm"
            variant={on ? "default" : "secondary"}
            className="shadow-md"
            aria-label="Hide dungeons until their map is found"
            aria-pressed={on}
            onClick={() => setOn(!on)}
          >
            {on ? <EyeOff /> : <Eye />}
          </Button>
        </TooltipTrigger>
        <TooltipContent side="left">{tip}</TooltipContent>
      </Tooltip>
    ),
  };
}
