import { Search } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { InfinitySwitches } from "@/routes/dev/header/infinity-switches";
import { openPalette } from "@/routes/dev/nav";
import { AgePicker } from "./age-picker";
import { LinkSpot } from "./link-spot";
import { ModeButton } from "./mode-button";
import { SlayChip } from "./slay-chip";
import { TimePicker } from "./time-picker";
import { WhereLabel } from "./where-label";

/** The window's head, always on screen: where Link is, Find anything and
 * the window mode, then his age, the time, where he stands and the
 * infinite switches and Slay enemies. */
export function Header() {
  return (
    <header className="flex flex-col gap-2.5 bg-surface p-4 pb-3">
      <div className="flex items-center gap-2">
        <WhereLabel />
        <TipButton
          label="Find anything"
          tip="⌘K"
          variant="ghost"
          onClick={openPalette}
        >
          <Search />
        </TipButton>
        <ModeButton />
      </div>
      <div className="flex flex-wrap justify-between items-center gap-2">
        <AgePicker />
        <TimePicker />
        <LinkSpot />
        <div className="ml-auto flex gap-1">
          <InfinitySwitches />
          <SlayChip />
        </div>
      </div>
    </header>
  );
}
