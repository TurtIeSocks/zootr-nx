import { Search } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import { InfinitySwitches } from "@/routes/dev/header/infinity-switches";
import { openPalette } from "@/routes/dev/nav";
import { AgePicker } from "./age-picker";
import { ModeButton } from "./mode-button";
import { TimePicker } from "./time-picker";
import { WhereLabel } from "./where-label";

/** The window's head, always on screen: where Link is, his age, the
 * search and the window mode, and the infinite switches. */
export function Header() {
  return (
    <header className="flex flex-col gap-3 bg-surface p-4 pb-3">
      <div className="flex items-start gap-2">
        <WhereLabel />
        <AgePicker />
        <TimePicker />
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
      <InfinitySwitches />
    </header>
  );
}
