import { useEffect, useState } from "react";
import { GhostButton } from "@/components/buttons/ghost";
import { InlineError } from "@/components/callout";
import { Disclosure } from "@/components/disclosure";
import { Spinner } from "@/components/load-gate";
import { Badge } from "@/components/ui/badge";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Notes } from "@/features/update/notes";
import { ReleaseLink } from "@/features/update/release-link";
import { message } from "@/lib/api";
import { day, fetchReleases, type Release } from "@/lib/release";
import { askedRepo, useUpdate } from "@/stores/update";

/** Props for {@link Changelog}. */
interface ChangelogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

/** Every release, newest first, each a fold of its notes with only the
 * newest open. Nothing is fetched until it opens. */
export function Changelog({ open, onOpenChange }: ChangelogProps) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="flex max-h-[80vh] max-w-[min(640px,calc(100%-4rem))] flex-col">
        <DialogHeader>
          <DialogTitle>Changelog</DialogTitle>
          <DialogDescription>What each release changed.</DialogDescription>
        </DialogHeader>
        {/* The content unmounts while closed, so each open fetches anew. */}
        <Releases />
      </DialogContent>
    </Dialog>
  );
}

/** Where the list stands: fetching, more to fetch, all fetched, or failed. */
type Status = "loading" | "more" | "end" | "error";

/** The releases, a page at a time: the first on mount, each older page
 * when asked for. */
function Releases() {
  const [pages, setPages] = useState(1);
  // biome-ignore lint/plugin/subscriptionLands: one fetch effect writes the list, the status and the error together and the list and the footer, siblings, read them, so they live above both.
  const [list, setList] = useState<Release[]>([]);
  // biome-ignore lint/plugin/subscriptionLands: written with the list by the fetch effect and read by the footer and its Load Older button, which write the page.
  const [status, setStatus] = useState<Status>("loading");
  // biome-ignore lint/plugin/subscriptionLands: written with the status by the fetch effect and read by the footer.
  const [error, setError] = useState<string>();
  // Counts the retries of a failed page, which refetch it.
  const [tries, setTries] = useState(0);

  // biome-ignore lint/correctness/useExhaustiveDependencies: fetches again on a retry
  useEffect(() => {
    let live = true;
    setStatus("loading");
    fetchReleases(askedRepo(), pages).then(
      ({ releases, more }) => {
        if (!live) return;
        setList((l) => [...l, ...releases]);
        setStatus(more ? "more" : "end");
      },
      (e: unknown) => {
        if (!live) return;
        setError(message(e));
        setStatus("error");
      },
    );
    return () => {
      live = false;
    };
  }, [pages, tries]);

  return (
    <div className="-mx-5 min-h-0 flex-1 overflow-auto border-line border-t px-5">
      <div className="flex flex-col gap-2 pt-4">
        {list.map((r, i) => (
          <ReleaseNotes key={r.version} release={r} newest={i === 0} />
        ))}
      </div>
      <div className="flex justify-center py-4">
        {status === "loading" && <Spinner />}
        {status === "more" && (
          <GhostButton onClick={() => setPages(pages + 1)}>
            Load Older Releases
          </GhostButton>
        )}
        {status === "end" && list.length === 0 && (
          <p className="text-ink-muted text-sm">No releases yet</p>
        )}
        {status === "error" && (
          <div className="flex flex-col items-center gap-2">
            <InlineError error={`Couldn't reach GitHub\n\n${error}`} />
            <GhostButton onClick={() => setTries(tries + 1)}>
              Try Again
            </GhostButton>
          </div>
        )}
      </div>
    </div>
  );
}

/** Props for {@link ReleaseNotes}. */
interface ReleaseNotesProps {
  release: Release;
  /** Opens at the start. The rest start closed. */
  newest: boolean;
}

/** One release, a fold headed by its version and date. Its notes render
 * once it first opens. */
function ReleaseNotes({ release, newest }: ReleaseNotesProps) {
  const [open, setOpen] = useState(newest);

  return (
    <Disclosure
      title={
        <>
          v{release.version}
          <CurrentBadge version={release.version} />
        </>
      }
      meta={release.published && day(release.published)}
      open={open}
      onOpenChange={setOpen}
      lazy
    >
      <div className="pr-4 pb-4 pl-10">
        <ReleaseLink href={release.url}>Release Page</ReleaseLink>
        <Notes md={release.notes} className="pt-1.5" />
      </div>
    </Disclosure>
  );
}

/** "Current Version", when `version` is the one running. */
function CurrentBadge({ version }: { version: string }) {
  const current = useUpdate((s) => s.current === version);

  return current && <Badge variant="info">Current Version</Badge>;
}
