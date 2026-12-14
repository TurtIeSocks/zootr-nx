import { TriangleAlert } from "lucide-react";
import { GhostButton } from "@/components/buttons/ghost";
import { Callout, InlineError } from "@/components/callout";
import { Tip } from "@/components/tip";
import { WhyButton } from "@/components/why-button";
import { Notes } from "@/features/update/notes";
import { ReleaseLink } from "@/features/update/release-link";
import {
  failedInstall,
  installInCard,
  useCardOpen,
  useOffer,
} from "@/features/update/use-install";
import { CLOSE_GAME } from "@/lib/config";
import { day, type Release } from "@/lib/release";
import { useSeeds } from "@/stores/seeds";
import { useUpdate } from "@/stores/update";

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
  useOffer(release.version);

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
              <GhostButton onClick={onSkip}>Skip This Version</GhostButton>
            </Tip>
          ) : (
            <span />
          )}
          <InstallButton />
        </div>
        <InstallStatus />
        <SourceNote />
      </div>
    </>
  );
}

/** The install's button, across from skip. Subscribes to the updater's
 * offer, the download's progress and whether a game runs. */
function InstallButton() {
  const update = useUpdate((s) => s.installable);
  const progress = useUpdate((s) => s.progress);
  const running = useSeeds((s) => s.running);

  if (!update) return null;

  return (
    <WhyButton
      size="sm"
      disabled={progress !== null}
      why={running && CLOSE_GAME}
      onClick={installInCard}
    >
      {progress ? "Installing…" : "Install & Restart"}
    </WhyButton>
  );
}

/** How far the install got, and why it failed. Subscribes to the
 * updater's offer. */
function InstallStatus() {
  const update = useUpdate((s) => s.installable);

  if (!update) return null;

  return (
    <>
      <DownloadBar />
      <InstallError />
    </>
  );
}

/** The download's bar, once it started. Subscribes to its progress. */
function DownloadBar() {
  const progress = useUpdate((s) => s.progress);

  if (!progress) return null;

  const share = progress.total ? progress.done / progress.total : null;

  return (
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
  );
}

/** Why the install failed, where it was started, until the card closes.
 * Subscribes to the failure. */
function InstallError() {
  const error = useUpdate((s) => s.error);

  useCardOpen();

  return <InlineError error={error ? failedInstall(error) : undefined} />;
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
