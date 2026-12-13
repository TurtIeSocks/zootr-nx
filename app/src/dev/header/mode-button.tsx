import { PanelTop } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { ModeList } from "@/pop-out/mode-list";
import { openModeMenu } from "@/pop-out/mode-menu";
import { useBar } from "@/pop-out/overlay";
import { padDriven } from "@/pop-out/pad";

/** The window's mode: a window, floating over the game, or docked to it.
 * Hidden while the bar shows, since the bar has the same button. The
 * system menu by pointer, the same picks as a list by controller, which
 * can't drive a system menu. */
export function ModeButton() {
  const [open, setOpen] = useState(false);

  if (useBar()) return null;

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label="Window mode"
          onClick={(e) => {
            if (padDriven()) return;
            e.preventDefault();
            void openModeMenu();
          }}
        >
          <PanelTop />
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className="w-60 p-1">
        <ModeList close={() => setOpen(false)} />
      </PopoverContent>
    </Popover>
  );
}
