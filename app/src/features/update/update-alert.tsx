import { CircleArrowUp } from "lucide-react";
import { useState } from "react";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { WhyButton } from "@/components/why-button";
import { ReleaseCard } from "@/features/update/release-card";
import { restart, useOffer } from "@/features/update/use-install";
import { useNewer } from "@/features/update/use-newer";
import { CLOSE_GAME } from "@/lib/config";
import type { Release } from "@/lib/release";
import { useSeeds } from "@/stores/seeds";
import { skip, useUpdate } from "@/stores/update";

/** Says a newer release is out, in a line above the foot's status row: its
 * version opens what changed, and Restart installs it once the updater can.
 * Absent while there's none or it was skipped. */
export function UpdateAlert() {
  const latest = useNewer();

  return latest && <UpdateLine latest={latest} />;
}

/** The line itself, once there is a release to say. Asks the updater about
 * the release. */
function UpdateLine({ latest }: { latest: Release }) {
  useOffer(latest.version);

  return (
    <div className="flex items-center gap-2 rounded-md bg-primary-soft py-2 pr-2 pl-2.5 text-[12.5px] text-primary-ink">
      <CircleArrowUp aria-hidden className="size-3.5 shrink-0" />
      <ReleasePopover latest={latest} />
      <RestartButton />
    </div>
  );
}

/** Props for {@link ReleasePopover}. */
interface ReleasePopoverProps {
  latest: Release;
}

/** The release's version, which opens its card in a popover. Holds the
 * popover's open state. */
function ReleasePopover({ latest }: ReleasePopoverProps) {
  const [open, setOpen] = useState(false);

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <button
          type="button"
          className="min-w-0 flex-1 cursor-pointer truncate text-left"
        >
          <b className="font-semibold">v{latest.version}</b> <ReadyWord />
        </button>
      </PopoverTrigger>
      <PopoverContent side="right" align="end" className="w-96 p-0">
        <ReleaseCard
          release={latest}
          onSkip={() => {
            skip(latest.version);
            setOpen(false);
          }}
        />
      </PopoverContent>
    </Popover>
  );
}

/** Whether the release is ready to install or only out. Subscribes to the
 * updater's offer. */
function ReadyWord() {
  const update = useUpdate((s) => s.installable);

  return update ? "is ready" : "is out";
}

/** The line's Restart, once the updater can install the release. Subscribes
 * to the updater's offer, the download's progress and whether a game
 * runs. */
function RestartButton() {
  const update = useUpdate((s) => s.installable);
  const progress = useUpdate((s) => s.progress);
  const running = useSeeds((s) => s.running);

  if (!update) return null;

  return (
    <WhyButton
      size="sm"
      className="h-6 px-2 text-xs"
      disabled={progress !== null}
      why={running && CLOSE_GAME}
      onClick={restart}
    >
      {progress ? "Installing…" : "Restart"}
    </WhyButton>
  );
}
