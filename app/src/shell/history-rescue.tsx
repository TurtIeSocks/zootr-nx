import { FolderOpen } from "lucide-react";
import { useEffect } from "react";
import { commands } from "@/bindings";
import { ArmedButton } from "@/components/armed-button";
import { GhostButton } from "@/components/buttons/ghost";
import { InlineError } from "@/components/callout";
import { ReleaseCard, ReleaseLink } from "@/features/update";
import { call, message } from "@/lib/api";
import { RELEASES_REPO } from "@/lib/release";
import { refresh } from "@/stores/seeds";
import { useShell } from "@/stores/shell";
import { useUpdate } from "@/stores/update";

/** Where every release is, for a build that heard of none. */
const RELEASES = `https://github.com/${RELEASES_REPO}/releases/latest`;

/** Why the seed history didn't load, and the ways out: the update when
 * one is out, its folder, or setting it aside for a new one. Shown in
 * place of the app, which can't start without it. */
export function HistoryRescue({ error }: { error: string }) {
  const act = (f: () => Promise<unknown>) => () => {
    useShell.setPath("settings.rescue.failed", undefined);
    f().catch((e: unknown) =>
      useShell.setPath("settings.rescue.failed", message(e)),
    );
  };
  const reveal = act(() => call(commands.revealHistory()));
  const setAside = act(async () => {
    await call(commands.historySetAside());
    await refresh();
  });

  // What failed is forgotten with the page.
  useEffect(
    () => () => useShell.setPath("settings.rescue.failed", undefined),
    [],
  );

  return (
    <div className="mx-auto flex max-w-xl flex-col gap-4 px-6 py-12 text-sm">
      <InlineError error={error} />
      <p className="text-ink-muted">
        A newer zootr-nx (a nightly, or a later release) may have saved your
        seed history. Updating reads it.
      </p>
      <Newest />
      <div className="flex items-center gap-2">
        <GhostButton onClick={reveal}>
          <FolderOpen className="size-3.5" />
          Show Folder
        </GhostButton>
        <ArmedButton
          variant="danger-ghost"
          size="sm"
          verb="set it aside"
          onAct={setAside}
        >
          Set Aside & Start Fresh
        </ArmedButton>
      </div>
      <p className="text-ink-faint text-xs">
        Setting it aside moves the history to a folder beside it and starts a
        new one. Nothing is deleted: a newer build can still read it there.
      </p>
      <RescueFailed />
    </div>
  );
}

/** The newest release, or a link to where they are for a build that heard
 * of none. */
function Newest() {
  const latest = useUpdate((s) => s.latest);

  return latest ? (
    <div className="rounded-md border border-line">
      <ReleaseCard release={latest} />
    </div>
  ) : (
    <p className="text-ink-muted">
      <ReleaseLink href={RELEASES}>Get the latest release</ReleaseLink>
    </p>
  );
}

/** Why the last way out failed, if it did. Subscribes to it. */
function RescueFailed() {
  const failed = useShell((s) => s.settings?.rescue?.failed);

  return failed && <InlineError error={failed} />;
}
