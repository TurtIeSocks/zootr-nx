import { CircleArrowUp, TriangleAlert } from "lucide-react";
import { useState } from "react";
import { Callout, InlineError } from "@/components/callout";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { WhyButton } from "@/components/why-button";
import { Notes, ReleaseLink } from "@/features/update/notes";
import {
  failedInstall,
  type InstallState,
  useInstall,
  useRestart,
} from "@/features/update/use-install";
import { useNewer } from "@/features/update/use-newer";
import { CLOSE_GAME } from "@/lib/config";
import { day, type Release } from "@/lib/release";
import { useSeeds } from "@/stores/seeds";
import { skip, useUpdate } from "@/stores/update";

/** The install's button, across from skip. */
function InstallButton({ update, progress, running, go }: InstallState) {
  if (!update) return null;
  return (
    <WhyButton
      size="sm"
      disabled={progress !== null}
      why={running && CLOSE_GAME}
      onClick={go}
    >
      {progress ? "Installing…" : "Install & Restart"}
    </WhyButton>
  );
}

/** What holds the install back, how far it got, or why it failed. */
function InstallStatus({ update, progress, error }: InstallState) {
  if (!update) return null;
  const share = progress?.total ? progress.done / progress.total : null;
  return (
    <>
      {progress && (
        <div
          role="progressbar"
          aria-label="Download"
          aria-valuenow={share === null ? undefined : Math.round(share * 100)}
          className="h-1 overflow-hidden rounded-full bg-surface-sunken"
        >
          <div
            className={`h-full bg-primary ${share === null ? "w-full animate-pulse" : ""}`}
            style={share === null ? undefined : { width: `${share * 100}%` }}
          />
        </div>
      )}
      <InlineError error={error ? failedInstall(error) : undefined} />
    </>
  );
}

/** Where a source build's update comes from, in place of the install. */
function SourceNote() {
  const release = useUpdate((s) => s.release);
  const commit = useUpdate((s) => s.commit);
  if (release) return null;
  return (
    <p className="text-ink-faint text-xs">
      Built from source{commit && ` (${commit})`}: pull and rebuild to update.
    </p>
  );
}

/** Warns when the release can't carry the installed Archipelago game on:
 * its AP contract isn't the seed's. Silent for a release whose notes name
 * none. */
function ApCompatNote({ release }: { release: Release }) {
  const slot = useSeeds((s) => s.history.installed?.ap_slot);
  const compat = useSeeds((s) => s.history.installed?.ap_compat);
  if (!slot || release.apCompat === null) return null;
  if (compat === release.apCompat) return null;
  return (
    <Callout tone="gold" icon={TriangleAlert} className="mx-4 mb-3">
      This update can't continue your Archipelago game. Finish it first, or keep
      this version for it.
    </Callout>
  );
}

/** Props for {@link ReleaseCard}. */
interface ReleaseCardProps {
  release: Release;
  /** Hides the release. Without it, there's no skip. */
  onSkip?: () => void;
}

/** The popover's content: what's out with links to its changelog and
 * release page, its notes, then skip and the install when the updater has
 * it, or for a source build, how to update it. */
export function ReleaseCard({ release, onSkip }: ReleaseCardProps) {
  const install = useInstall(release.version);
  return (
    <>
      <div className="flex items-start justify-between gap-3 border-line border-b px-4 py-2.5">
        <div>
          <p className="font-medium text-sm">zootr-nx v{release.version}</p>
          {release.published && (
            <p className="text-ink-faint text-xs">
              Published {day(release.published)}
            </p>
          )}
        </div>
        <div className="flex flex-col items-end gap-0.5 text-ink-faint text-xs">
          <ReleaseLink href={release.changelog}>Changelog</ReleaseLink>
          <ReleaseLink href={release.url}>Release Page</ReleaseLink>
        </div>
      </div>
      <Notes md={release.notes} className="max-h-80 overflow-auto px-4 py-5" />
      <ApCompatNote release={release} />
      <div className="flex flex-col gap-1.5 border-line border-t px-4 py-2.5">
        <div className="flex justify-between gap-2">
          {onSkip ? (
            <Tip tip="Hides this version until the next release">
              <Button size="sm" variant="ghost" onClick={onSkip}>
                Skip This Version
              </Button>
            </Tip>
          ) : (
            <span />
          )}
          <InstallButton {...install} />
        </div>
        <InstallStatus {...install} />
        <SourceNote />
      </div>
    </>
  );
}

/** Says a newer release is out, in a line above the foot's status row: its
 * version opens what changed, and Restart installs it once the updater can.
 * Absent while there's none or it was skipped. */
export function UpdateAlert() {
  const latest = useNewer();
  return latest && <UpdateLine latest={latest} />;
}

function UpdateLine({ latest }: { latest: Release }) {
  const [open, setOpen] = useState(false);
  const { update, progress, why, go } = useRestart(latest.version);
  return (
    <div className="flex items-center gap-2 rounded-md bg-primary-soft py-2 pr-2 pl-2.5 text-[12.5px] text-primary-ink">
      <CircleArrowUp aria-hidden className="size-3.5 shrink-0" />
      <Popover open={open} onOpenChange={setOpen}>
        <PopoverTrigger asChild>
          <button
            type="button"
            className="min-w-0 flex-1 cursor-pointer truncate text-left"
          >
            <b className="font-semibold">v{latest.version}</b>{" "}
            {update ? "is ready" : "is out"}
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
      {update && (
        <WhyButton
          size="sm"
          className="h-6 px-2 text-xs"
          disabled={progress !== null}
          why={why}
          onClick={go}
        >
          {progress ? "Installing…" : "Restart"}
        </WhyButton>
      )}
    </div>
  );
}
