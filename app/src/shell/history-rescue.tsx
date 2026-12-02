import { FolderOpen } from "lucide-react";
import { useState } from "react";
import { commands } from "@/bindings";
import { ArmedButton } from "@/components/armed-button";
import { InlineError } from "@/components/callout";
import { Button } from "@/components/ui/button";
import { call, message } from "@/lib/api";
import { refresh } from "@/stores/seeds";
import { useUpdate } from "@/stores/update";
import { ReleaseLink } from "@/update/notes";
import { RELEASES_REPO } from "@/update/release";
import { ReleaseCard } from "@/update/update-alert";

/** Where every release is, for a build that heard of none. */
const RELEASES = `https://github.com/${RELEASES_REPO}/releases/latest`;

/** Why the seed history didn't load, and the ways out: the update when
 * one is out, its folder, or setting it aside for a new one. Shown in
 * place of the app, which can't start without it. */
export function HistoryRescue({ error }: { error: string }) {
  const [latest] = useUpdate.usePath("latest");
  const [failed, setFailed] = useState<string | null>(null);
  const act = (f: () => Promise<unknown>) => () => {
    setFailed(null);
    f().catch((e: unknown) => setFailed(message(e)));
  };
  const reveal = act(() => call(commands.revealHistory()));
  const setAside = act(async () => {
    await call(commands.historySetAside());
    await refresh();
  });
  return (
    <div className="mx-auto flex max-w-xl flex-col gap-4 px-6 py-12 text-sm">
      <InlineError error={error} />
      <p className="text-ink-muted">
        A newer zootr-nx (a nightly, or a later release) may have saved your
        seed history. Updating reads it.
      </p>
      {latest ? (
        <div className="rounded-md border border-line">
          <ReleaseCard release={latest} />
        </div>
      ) : (
        <p className="text-ink-muted">
          <ReleaseLink href={RELEASES}>Get the latest release</ReleaseLink>
        </p>
      )}
      <div className="flex items-center gap-2">
        <Button variant="ghost" size="sm" onClick={reveal}>
          <FolderOpen className="size-3.5" />
          Show Folder
        </Button>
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
      {failed && <InlineError error={failed} />}
    </div>
  );
}
